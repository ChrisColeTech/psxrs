//! Which parts of a reserved range of this process are committed: the runs whose pages allow
//! a read or a write, as `mach_vm_region` reports them, merged where they touch. The guest
//! window is reserved with no access and committed by `mprotect` (the runner's
//! `commit_guest`), so these runs are the guest's committed memory.

/// The committed runs of `[base, base + size)`, as (offset from `base`, bytes), in order.
#[cfg(target_os = "macos")]
pub fn committed_runs(base: usize, size: u64) -> Vec<(u64, u64)> {
    let (start, end) = (base as u64, base as u64 + size);
    let mut runs: Vec<(u64, u64)> = Vec::new();
    let mut address = start;
    while address < end {
        let (mut at, mut bytes) = (address, 0u64);
        let mut info = [0u32; REGION_INFO_WORDS];
        let mut count = REGION_INFO_WORDS as u32;
        let mut object = 0u32;
        // SAFETY: every out-pointer is a local that outlives the call; `info` has the
        // `VM_REGION_BASIC_INFO_COUNT_64` words the flavor writes.
        let result = unsafe {
            mach_vm_region(
                mach_task_self_,
                &mut at,
                &mut bytes,
                VM_REGION_BASIC_INFO_64,
                info.as_mut_ptr(),
                &mut count,
                &mut object,
            )
        };
        if result != 0 || at >= end || bytes == 0 {
            break;
        }
        let (first, last) = (at.max(start), (at + bytes).min(end));
        if info[0] & (VM_PROT_READ | VM_PROT_WRITE) != 0 && first < last {
            let offset = first - start;
            match runs.last_mut() {
                Some((run, length)) if *run + *length == offset => *length += last - first,
                _ => runs.push((offset, last - first)),
            }
        }
        address = at + bytes;
    }
    runs
}

/// Elsewhere the whole range counts as committed.
#[cfg(not(target_os = "macos"))]
pub fn committed_runs(_base: usize, size: u64) -> Vec<(u64, u64)> {
    vec![(0, size)]
}

#[cfg(target_os = "macos")]
const REGION_INFO_WORDS: usize = 9;
#[cfg(target_os = "macos")]
const VM_REGION_BASIC_INFO_64: i32 = 9;
#[cfg(target_os = "macos")]
const VM_PROT_READ: u32 = 1;
#[cfg(target_os = "macos")]
const VM_PROT_WRITE: u32 = 2;

// `mach_task_self_` and `mach_vm_region`, declared here rather than through `libc`, whose
// mach bindings are deprecated in favour of the `mach2` crate.
#[cfg(target_os = "macos")]
unsafe extern "C" {
    static mach_task_self_: u32;
    fn mach_vm_region(
        task: u32,
        address: *mut u64,
        size: *mut u64,
        flavor: i32,
        info: *mut u32,
        count: *mut u32,
        object: *mut u32,
    ) -> i32;
}
