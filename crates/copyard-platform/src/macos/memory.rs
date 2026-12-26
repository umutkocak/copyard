//! Memory of this process, as the kernel counts it.

use std::ptr;

use crate::memory::Usage;

const TASK_VM_INFO: libc::task_flavor_t = 22;

/// The beginning of the kernel's structure of the same name.
#[repr(C)]
#[derive(Default)]
struct TaskVmInfo {
    virtual_size: u64,
    region_count: i32,
    page_size: i32,
    /// Sizes nobody asks for here.
    others: [u64; 13],
    compressed: u64,
    compressed_peak: u64,
    compressed_lifetime: u64,
    /// The "Memory" column of the Activity Monitor.
    footprint: u64,
}

unsafe extern "C" {
    static mach_task_self_: libc::mach_port_t;

    fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: usize) -> usize;
}

pub fn usage() -> Usage {
    let mut info = TaskVmInfo::default();
    let words = size_of::<TaskVmInfo>() / size_of::<libc::integer_t>();
    let mut count = words as libc::mach_msg_type_number_t;
    // SAFETY: the count tells the kernel how much space there is.
    let status =
        unsafe { libc::task_info(mach_task_self_, TASK_VM_INFO, (&raw mut info).cast(), &mut count) };
    if status != libc::KERN_SUCCESS {
        log::debug!("the kernel does not tell the memory use: error {status}");
        return Usage::default();
    }
    Usage { private_resident: info.footprint.saturating_sub(info.compressed), private_total: info.footprint }
}

pub fn trim() {
    // SAFETY: gives free pages of all heaps back; there is nothing to get wrong.
    unsafe { malloc_zone_pressure_relief(ptr::null_mut(), 0) };
}
