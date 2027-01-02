//! Keeps the clips the same on all devices of a user.
//!
//! The devices talk to each other directly and encrypted, and each one knows the others by
//! their public keys. There is no account, and no server sees a clip. What they tell each other
//! is decided in `copyard_core::store::sync`; this crate finds the devices, connects them, and
//! carries the messages.
//!
//! Everything runs on one thread, which exists only while [`Devices`] does.

mod engine;
mod link;
mod pair;
mod ticket;
mod wire;

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicIsize, Ordering},
    },
    thread,
};

use copyard_core::{Millis, Store, settings::History};
use tokio::sync::{mpsc, oneshot};

pub use ticket::Ticket;

/// A piece of work on the store.
pub type Job = Box<dyn FnOnce(&mut Store) + Send>;

/// The app that has the clips.
pub trait Home: Send + Sync + 'static {
    /// Runs the job on the store soon, on whatever thread that is done.
    fn run(&self, job: Job);

    /// The limits of the history on this device.
    fn limits(&self) -> History;

    fn tell(&self, event: Event);
}

/// What the app hears without asking.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Clips or folders are different because of another device.
    Changed,
    /// Which devices there are and what they do.
    Status(Status),
    /// The first device is connected, so this has to start again with the next start of the app.
    Joined,
    /// Another device took this one away. Nothing is told any more.
    Removed,
}

/// How far this device looks for the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// Only in the networks this device is in. Nothing outside of them hears of it.
    #[default]
    Nearby,
    /// Everywhere. Servers of the iroh project help the devices to find each other, and pass on
    /// what is encrypted if there is no direct way.
    Anywhere,
    /// The same with a server of one's own, given by its address.
    Relay(String),
}

/// This device.
#[derive(Clone)]
pub struct Me {
    /// Whoever has this is this device.
    pub secret: [u8; 32],
    pub name: String,
    /// `windows`, `macos`, `linux` or `android`.
    pub system: String,
}

impl Me {
    /// The secret key of a new device.
    pub fn new_secret() -> [u8; 32] {
        iroh::SecretKey::generate().to_bytes()
    }

    /// The public key, by which the others know this device.
    pub fn key(&self) -> String {
        iroh::SecretKey::from_bytes(&self.secret).public().to_string()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// The other devices of the user.
    pub devices: Vec<DeviceStatus>,
    /// Given while a device is being added.
    pub adding: Option<Adding>,
    /// Why nothing works at all, for example because there is no network.
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceStatus {
    pub key: String,
    pub name: String,
    pub system: String,
    pub is_connected: bool,
    pub seen_at: Option<Millis>,
    /// Clips that are still on their way from it.
    pub coming: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Adding {
    /// What the other device has to read or type in.
    pub ticket: String,
    /// Devices in the same network that are adding one as well.
    pub nearby: Vec<Nearby>,
    /// A device that wants to be connected. Both show the same number if nobody is in between.
    pub asking: Option<Asking>,
    pub result: Option<Result<String, AddError>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nearby {
    pub key: String,
    pub name: String,
    pub system: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asking {
    pub name: String,
    pub system: String,
    /// Six digits.
    pub code: String,
    /// The user said yes here and has to do so on the other device.
    pub is_confirmed: bool,
}

/// Why a device was not added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddError {
    /// That is no code of Copyard.
    NoTicket,
    /// Nobody answers.
    Unreachable,
    /// The other device no longer shows this code, or someone said no.
    Refused,
}

enum Command {
    Changed,
    Look,
    Add(bool),
    UseTicket(String),
    Pick(String),
    Confirm(bool),
    Rename(String, String),
    Remove(String),
    Leave(oneshot::Sender<()>),
    Stop,
}

/// How many connections of this process were given up and are not over yet. The next one waits
/// for them to get their port, because that is where the other devices look for it.
static LEAVING: AtomicIsize = AtomicIsize::new(0);

/// The connection to the other devices. It ends when this is dropped.
pub struct Devices {
    commands: mpsc::UnboundedSender<Command>,
}

impl Devices {
    pub fn start(me: Me, reach: Reach, home: Arc<dyn Home>) -> io::Result<Devices> {
        let (commands, inbox) = mpsc::unbounded_channel();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        thread::Builder::new().name("devices".into()).spawn(move || {
            runtime.block_on(engine::run(me, reach, home, inbox));
            // Nothing that is left is worth waiting for.
            runtime.shutdown_background();
            LEAVING.fetch_sub(1, Ordering::SeqCst);
        })?;
        Ok(Devices { commands })
    }

    /// Something may have changed in the store. The others hear of it.
    pub fn changed(&self) {
        self.send(Command::Changed);
    }

    /// The user is there. Devices that are away are looked for again at once.
    pub fn look(&self) {
        self.send(Command::Look);
    }

    /// Lets a new device connect, or stops that.
    pub fn add(&self, is_adding: bool) {
        self.send(Command::Add(is_adding));
    }

    /// Connects to the device that shows this.
    pub fn use_ticket(&self, ticket: String) {
        self.send(Command::UseTicket(ticket));
    }

    /// Asks a device from [`Adding::nearby`].
    pub fn pick(&self, key: String) {
        self.send(Command::Pick(key));
    }

    /// Whether both devices show the same number.
    pub fn confirm(&self, is_same: bool) {
        self.send(Command::Confirm(is_same));
    }

    pub fn rename(&self, key: String, name: String) {
        self.send(Command::Rename(key, name));
    }

    /// Takes a device away from all others.
    pub fn remove(&self, key: String) {
        self.send(Command::Remove(key));
    }

    /// Takes this device away from the others and forgets them. The answer comes when those
    /// that are there have heard of it, or after a moment.
    pub fn leave(self) -> oneshot::Receiver<()> {
        let (done, wait) = oneshot::channel();
        self.send(Command::Leave(done));
        wait
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            log::debug!("the connection to the other devices has ended");
        }
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        LEAVING.fetch_add(1, Ordering::SeqCst);
        let _ = self.commands.send(Command::Stop);
    }
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("the store: {0}")]
    Store(#[from] copyard_core::StoreError),
    #[error("the connection: {0}")]
    Connection(String),
    #[error("a message cannot be read: {0}")]
    Message(#[from] serde_json::Error),
    #[error("the app has ended")]
    Ended,
    #[error("it took too long")]
    Late,
}

/// The network library has an error type for every step. What matters is that it went wrong.
fn broken(error: impl std::fmt::Display) -> Error {
    Error::Connection(error.to_string())
}

type Outcome<T> = std::result::Result<T, Error>;
