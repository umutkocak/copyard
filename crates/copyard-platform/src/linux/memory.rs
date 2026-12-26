//! Memory of this process, as the kernel counts it.

use std::fs;

use super::smaps;
use crate::memory::Usage;

pub fn usage() -> Usage {
    fs::read_to_string("/proc/self/smaps_rollup")
        .map(|rollup| smaps::usage(&rollup))
        .inspect_err(|error| log::debug!("the kernel does not tell the memory use: {error}"))
        .unwrap_or_default()
}

pub fn trim() {
    // SAFETY: gives free pages of the C allocator back; there is nothing to get wrong.
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::malloc_trim(0);
    }
}
