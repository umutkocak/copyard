//! Giving memory back while the panel is hidden.

use crate::sys;

/// Memory of this process, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Physical memory only this process uses: the "Memory" column of Task Manager.
    pub private_resident: u64,
    /// All memory it has reserved for itself, in RAM or not.
    pub private_total: u64,
}

pub fn usage() -> Usage {
    sys::memory::usage()
}

/// Hands unused pages back to the system. Cheap; the pages come back when touched.
pub fn trim() {
    sys::memory::trim();
}
