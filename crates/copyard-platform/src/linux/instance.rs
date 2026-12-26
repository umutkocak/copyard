//! One Copyard per user session.

use super::{dirs, unix};

pub struct Instance {
    _lock: unix::instance::Instance,
}

impl Instance {
    pub fn acquire(
        id: &str,
        message: &str,
        on_message: impl Fn(String) + Send + 'static,
    ) -> Option<Instance> {
        let dir = dirs::runtime().unwrap_or_else(crate::dirs::data);
        unix::instance::Instance::acquire(&dir, id, message, on_message).map(|lock| Instance { _lock: lock })
    }
}

pub fn send(id: &str, message: &str) -> crate::instance::Sent {
    let dir = dirs::runtime().unwrap_or_else(crate::dirs::data);
    unix::instance::send(&dir, id, message)
}

pub fn is_running(id: &str) -> bool {
    unix::instance::is_running(&dirs::runtime().unwrap_or_else(crate::dirs::data), id)
}
