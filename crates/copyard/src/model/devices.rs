//! The other devices of the user. The connection to them only exists while there is one, or
//! while one is being added.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use copyard_core::settings::History;
use copyard_platform::device;
use copyard_sync::{Event, Home, Job, Me, Reach, Status};
use futures::{StreamExt, channel::mpsc};
use gpui::{AsyncApp, Context, Task, WeakEntity};

use super::{Change, Model, worker::Worker};

/// Whoever has this file is this device for the others.
const KEY: &str = "device.key";

/// The old connection lets go of its place in the network first.
const TIME_TO_END: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct Devices {
    /// Where the key is kept. Tests and pictures have no place for it, and no network.
    folder: Option<PathBuf>,
    sync: Option<Arc<copyard_sync::Devices>>,
    pub status: Status,
    /// Another device took this one away, and the user did not see that yet.
    pub was_removed: bool,
    is_adding: bool,
    limits: Arc<Mutex<History>>,
    events: Option<Task<()>>,
}

impl Devices {
    pub fn new(folder: Option<PathBuf>) -> Devices {
        Devices { folder, ..Devices::default() }
    }

    /// The user opened the panel and wants to see what was copied elsewhere.
    pub fn look(&self) {
        if let Some(sync) = &self.sync {
            sync.look();
        }
    }

    pub(super) fn set_limits(&self, limits: &History) {
        *self.limits.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = limits.clone();
    }
}

/// What the connection sees of the app.
struct App {
    worker: Worker,
    limits: Arc<Mutex<History>>,
    events: mpsc::UnboundedSender<Event>,
}

impl Home for App {
    fn run(&self, job: Job) {
        self.worker.run_for_device(job);
    }

    fn limits(&self) -> History {
        self.limits.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn tell(&self, event: Event) {
        let _ = self.events.unbounded_send(event);
    }
}

impl Model {
    pub fn devices(&self) -> &Devices {
        &self.devices
    }

    #[cfg(feature = "snapshots")]
    pub fn devices_mut(&mut self) -> &mut Devices {
        &mut self.devices
    }

    /// How the other devices call this one.
    pub fn device_name(&self) -> String {
        let name = self.settings.devices.name.trim();
        if !name.is_empty() {
            return name.to_owned();
        }
        if cfg!(feature = "snapshots") { "Desk".to_owned() } else { device::name() }
    }

    pub(super) fn open_devices(&mut self, cx: &mut Context<Self>) {
        self.devices.set_limits(&self.settings.history);
        if self.settings.devices.on {
            self.connect(cx);
        }
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.devices.folder.clone().filter(|_| self.devices.sync.is_none()) else {
            return;
        };
        let secret = match secret(&folder) {
            Ok(secret) => secret,
            Err(error) => {
                log::warn!("the key of this device cannot be read or written: {error}");
                self.devices.status.problem = Some(error.to_string());
                return cx.notify();
            }
        };
        let chosen = &self.settings.devices;
        let reach = match (chosen.anywhere, chosen.relay.trim()) {
            (false, _) => Reach::Nearby,
            (true, "") => Reach::Anywhere,
            (true, relay) => Reach::Relay(relay.to_owned()),
        };
        let me = Me { secret, name: self.device_name(), system: device::SYSTEM.to_owned() };
        let (events, mut inbox) = mpsc::unbounded();
        let app = App { worker: self.worker.clone(), limits: self.devices.limits.clone(), events };
        let sync = match copyard_sync::Devices::start(me, reach, Arc::new(app)) {
            Ok(sync) => Arc::new(sync),
            Err(error) => {
                log::warn!("the connection to other devices did not start: {error}");
                self.devices.status.problem = Some(error.to_string());
                return cx.notify();
            }
        };
        self.worker.tell_devices(&sync);
        if self.devices.is_adding {
            sync.add(true);
        }
        self.devices.sync = Some(sync);
        self.devices.events = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Some(event) = inbox.next().await {
                if this.update(cx, |this, cx| this.on_device(event, cx)).is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.devices.sync = None;
        self.devices.events = None;
        self.devices.status = Status::default();
        cx.notify();
    }

    /// Starts again after something changed that holds from the beginning.
    fn reconnect(&mut self, cx: &mut Context<Self>) {
        if self.devices.sync.is_none() {
            return;
        }
        self.devices.sync = None;
        self.devices.events = None;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(TIME_TO_END).await;
            let _ = this.update(cx, |this, cx| this.connect(cx));
        })
        .detach();
    }

    fn on_device(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Changed => {
                self.pictures.retry_missing_icons();
                self.clips_changed(cx);
            }
            Event::Status(status) => {
                self.devices.status = status;
                cx.notify();
            }
            Event::Joined => {
                self.devices.was_removed = false;
                self.update_settings(|settings| settings.devices.on = true, cx);
            }
            Event::Removed => {
                self.devices.was_removed = true;
                self.forget_devices(cx);
            }
        }
    }

    /// The next connection is a new device for everyone.
    fn forget_devices(&mut self, cx: &mut Context<Self>) {
        self.disconnect(cx);
        if let Some(folder) = &self.devices.folder
            && let Err(error) = fs::remove_file(folder.join(KEY))
        {
            log::warn!("the key of this device is still there: {error}");
        }
        self.update_settings(|settings| settings.devices.on = false, cx);
        cx.emit(Change::Settings);
    }

    /// The user wants to connect a device, or has closed the page for it.
    pub fn add_device(&mut self, is_adding: bool, cx: &mut Context<Self>) {
        self.devices.is_adding = is_adding;
        if is_adding {
            self.devices.was_removed = false;
        }
        match &self.devices.sync {
            Some(sync) => sync.add(is_adding),
            None if is_adding => self.connect(cx),
            None => {}
        }
        // Nobody was added, so there is nobody to talk to.
        if !is_adding && !self.settings.devices.on {
            self.disconnect(cx);
        }
    }

    /// Something the user does with the devices that are there.
    pub fn with_devices(&self, act: impl FnOnce(&copyard_sync::Devices)) {
        if let Some(sync) = &self.devices.sync {
            act(sync);
        }
    }

    pub fn rename_this_device(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim().to_owned();
        if name == self.device_name() {
            return;
        }
        self.update_settings(|settings| settings.devices.name = name, cx);
        if let Some(folder) = &self.devices.folder
            && let Ok(secret) = secret(folder)
        {
            let me = Me { secret, name: String::new(), system: String::new() };
            let name = self.device_name();
            self.with_devices(|sync| sync.rename(me.key(), name));
        }
        cx.notify();
    }

    pub fn set_anywhere(&mut self, anywhere: bool, cx: &mut Context<Self>) {
        self.update_settings(|settings| settings.devices.anywhere = anywhere, cx);
        self.reconnect(cx);
    }

    /// Takes this device away from the others. The clips stay everywhere.
    pub fn leave_devices(&mut self, cx: &mut Context<Self>) {
        let Some(sync) = self.devices.sync.take() else { return };
        let Some(sync) = Arc::into_inner(sync) else { return };
        let left = sync.leave();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let _ = left.await;
            let _ = this.update(cx, |this, cx| this.forget_devices(cx));
        })
        .detach();
    }
}

/// The key of this device. It gets one when it needs it for the first time.
fn secret(folder: &Path) -> io::Result<[u8; 32]> {
    let file = folder.join(KEY);
    match fs::read(&file) {
        Ok(key) => {
            if let Ok(key) = <[u8; 32]>::try_from(key) {
                return Ok(key);
            }
            log::warn!("the key of this device is broken, it gets a new one");
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let key = Me::new_secret();
    write_for_me(&file, &key)?;
    Ok(key)
}

/// Nobody else on this computer may read it.
fn write_for_me(file: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_keeps_its_key() {
        let folder = std::env::temp_dir().join(format!("copyard-device-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let first = secret(&folder).unwrap();
        assert_eq!(secret(&folder).unwrap(), first);
        fs::write(folder.join(KEY), "broken").unwrap();
        let second = secret(&folder).unwrap();
        assert_ne!(second, first);
        assert_eq!(secret(&folder).unwrap(), second);
        fs::remove_dir_all(&folder).unwrap();
    }
}
