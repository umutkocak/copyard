use windows::Win32::System::{
    Memory::{HeapOptimizeResources, HeapSetInformation},
    ProcessStatus::{
        EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
        PROCESS_MEMORY_COUNTERS_EX2,
    },
    SystemServices::{HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, HEAP_OPTIMIZE_RESOURCES_INFORMATION},
    Threading::GetCurrentProcess,
};

use crate::memory::Usage;

pub fn usage() -> Usage {
    exact_usage().or_else(older_usage).unwrap_or_default()
}

/// Known since the updates of September 2023 for Windows 10 22H2 and Windows 11.
fn exact_usage() -> Option<Usage> {
    let counters: PROCESS_MEMORY_COUNTERS_EX2 = counters()?;
    let usage = Usage {
        private_resident: counters.PrivateWorkingSetSize as u64,
        private_total: counters.PrivateUsage as u64,
    };
    // A Windows that does not know the field may leave it empty without an error.
    (usage.private_resident > 0).then_some(usage)
}

/// Older versions only tell the whole working set, which also has memory shared with others.
fn older_usage() -> Option<Usage> {
    let counters: PROCESS_MEMORY_COUNTERS_EX = counters()?;
    Some(Usage {
        private_resident: counters.WorkingSetSize as u64,
        private_total: counters.PrivateUsage as u64,
    })
}

/// `T` is one of the `PROCESS_MEMORY_COUNTERS` structures, which differ in length only.
fn counters<T: Default>() -> Option<T> {
    let mut counters = T::default();
    let size = size_of::<T>() as u32;
    let start = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), start, size) }.ok()?;
    Some(counters)
}

pub fn trim() {
    let request =
        HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    let result = unsafe {
        // First give back what the heaps keep for later, then take everything out of RAM.
        HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some((&raw const request).cast()),
            size_of_val(&request),
        )
        .and(EmptyWorkingSet(GetCurrentProcess()))
    };
    if let Err(error) = result {
        log::warn!("could not give memory back: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_is_plausible_with_both_structures() {
        for usage in [exact_usage(), older_usage()].into_iter().flatten() {
            assert!(usage.private_resident > 100_000, "{usage:?}");
            assert!(usage.private_total > 100_000, "{usage:?}");
        }
        assert_ne!(usage(), Usage::default());
    }

    #[test]
    fn trimmed_memory_is_still_there() {
        let data = vec![7u8; 32 << 20];
        trim();
        assert!(data.iter().all(|byte| *byte == 7));
    }
}
