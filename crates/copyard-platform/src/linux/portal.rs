//! Global shortcuts on Wayland, where only the desktop sees every key. An app asks for them
//! through the GlobalShortcuts portal. The desktop shows them to the user, who may refuse
//! or choose other keys.

use std::{
    collections::BTreeMap,
    pin::pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::Duration,
};

use ashpd::desktop::{
    Session,
    global_shortcuts::{GlobalShortcuts, NewShortcut},
};
use futures::{
    StreamExt,
    channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
    select,
};

use super::{APP_ID, keys};
use crate::hotkey::{HotkeyError, Key, Shortcut};

/// The app sets its shortcuts one by one, but the user should only be asked once.
const GATHER_TIME: Duration = Duration::from_millis(150);
/// How long starting may take to find out whether there is a portal.
const ANSWER_TIME: Duration = Duration::from_secs(1);
const ADVICE: &str = "add a shortcut in the settings of your desktop that runs \"copyard\"";
/// Copyard borrows the paste keys while it pastes a stack. That needs an app that can press
/// them itself, and here every loan would be a question to the user.
const PASTE: Shortcut = Shortcut { ctrl: true, alt: false, shift: false, meta: false, key: Key::Char('V') };

type Slots = BTreeMap<u32, Shortcut>;

pub struct Hotkeys {
    slots: Arc<Mutex<Slots>>,
    changes: UnboundedSender<()>,
}

impl Hotkeys {
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        let slots = Arc::new(Mutex::new(Slots::new()));
        let (changes, changed) = unbounded();
        let (answer, answered) = mpsc::channel();
        let wanted = slots.clone();
        thread::Builder::new()
            .name("copyard-hotkeys".to_owned())
            .spawn(move || {
                if let Err(error) = zbus::block_on(run(&wanted, changed, &answer, &on_press)) {
                    log::warn!("global shortcuts do not work: {error}");
                    let _ = answer.send(false);
                }
            })
            .map_err(|error| HotkeyError::Unsupported(error.to_string()))?;
        match answered.recv_timeout(ANSWER_TIME) {
            Ok(false) => Err(HotkeyError::Unsupported(ADVICE.to_owned())),
            // No answer yet: at login the portal starts together with Copyard.
            Ok(true) | Err(_) => Ok(Hotkeys { slots, changes }),
        }
    }

    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        let allowed = shortcut.filter(|shortcut| *shortcut != PASTE);
        let mut slots = lock(&self.slots);
        let previous = match allowed {
            Some(shortcut) => slots.insert(slot, shortcut),
            None => slots.remove(&slot),
        };
        if previous != allowed {
            let _ = self.changes.unbounded_send(());
        }
        if shortcut != allowed {
            return Err(HotkeyError::Unsupported("the paste keys belong to the app in front".to_owned()));
        }
        Ok(())
    }
}

/// Runs until the app drops its [`Hotkeys`].
async fn run(
    slots: &Mutex<Slots>,
    mut changes: UnboundedReceiver<()>,
    answer: &mpsc::Sender<bool>,
    on_press: &impl Fn(u32),
) -> ashpd::Result<()> {
    introduce().await;
    let portal = GlobalShortcuts::new().await?;
    // ashpd takes a portal that is not there for an old one.
    portal.get_property::<u32>("version").await?;
    let mut presses = pin!(portal.receive_activated().await?.fuse());
    let mut owners = portal.receive_owner_changed().await?.fuse();
    let _ = answer.send(true);

    let mut bound = Slots::new();
    let mut session = None;
    loop {
        select! {
            press = presses.next() => {
                let Some(press) = press else { return Ok(()) };
                let pressed = bound
                    .iter()
                    .find(|(slot, shortcut)| id(**slot, shortcut) == press.shortcut_id());
                pressed.into_iter().for_each(|(slot, _)| on_press(*slot));
                continue;
            }
            change = changes.next() => {
                if change.is_none() {
                    return Ok(());
                }
                thread::sleep(GATHER_TIME);
                while changes.try_recv().is_ok() {}
            }
            owner = owners.next() => {
                if owner.flatten().is_none() {
                    continue;
                }
                // The portal was started again and has forgotten Copyard.
                introduce().await;
                session = None;
                bound.clear();
            }
        }
        let wanted = lock(slots).clone();
        if wanted != bound {
            session = bind(&portal, session.take(), &wanted).await;
            bound = wanted;
        }
    }
}

/// Desktops remember what the user allowed under this name.
async fn introduce() {
    let told = async { ashpd::register_host_app(APP_ID.parse()?).await };
    if let Err(error) = told.await {
        log::info!("the desktop does not know Copyard by name: {error}");
    }
}

/// A session takes its shortcuts once, so changing them needs a new one.
async fn bind(
    portal: &GlobalShortcuts,
    previous: Option<Session<GlobalShortcuts>>,
    slots: &Slots,
) -> Option<Session<GlobalShortcuts>> {
    if let Some(previous) = previous
        && let Err(error) = previous.close().await
    {
        log::debug!("the old shortcuts could not be given back: {error}");
    }
    if slots.is_empty() {
        return None;
    }
    let refused = |error: &ashpd::Error| log::warn!("the desktop did not give out the shortcuts: {error}");
    let session = portal.create_session(Default::default()).await;
    let session = session.inspect_err(refused).ok()?;
    let shortcuts: Vec<NewShortcut> = slots.iter().map(|(slot, shortcut)| entry(*slot, shortcut)).collect();
    let answer = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await
        .and_then(|request| request.response());
    if let Err(error) = answer {
        refused(&error);
    }
    Some(session)
}

fn entry(slot: u32, shortcut: &Shortcut) -> NewShortcut {
    let description = format!("Copyard shortcut {}", shortcut.caps().join("+"));
    let trigger = keys::portal_trigger(shortcut);
    NewShortcut::new(id(slot, shortcut), description).preferred_trigger(trigger.as_str())
}

/// The keys are part of the name: desktops only look at the wanted keys of a shortcut they
/// have not seen before.
fn id(slot: u32, shortcut: &Shortcut) -> String {
    format!("slot-{slot}-{}", shortcut.to_string().replace('+', "-"))
}

fn lock(slots: &Mutex<Slots>) -> MutexGuard<'_, Slots> {
    slots.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_shortcut_gets_a_new_name() {
        let name = |slot, keys: &str| id(slot, &keys.parse().unwrap());
        assert_eq!(name(1, "ctrl+shift+v"), "slot-1-ctrl-shift-v");
        assert_ne!(name(1, "ctrl+shift+v"), name(2, "ctrl+shift+v"));
        assert_ne!(name(1, "ctrl+shift+v"), name(1, "ctrl+alt+v"));
    }
}
