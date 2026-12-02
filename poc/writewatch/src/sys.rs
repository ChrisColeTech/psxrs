//! The Windows calls the proof of concept makes, declared by hand so that it needs no crate.

use std::ffi::c_void;

pub type Handle = *mut c_void;

pub const MEM_COMMIT: u32 = 0x1000;
pub const MEM_RESERVE: u32 = 0x2000;
pub const MEM_DECOMMIT: u32 = 0x4000;
pub const MEM_WRITE_WATCH: u32 = 0x20_0000;
pub const PAGE_READWRITE: u32 = 0x04;
pub const PAGE_READONLY: u32 = 0x02;
pub const PAGE_EXECUTE_READWRITE: u32 = 0x40;
pub const FILE_MAP_ALL_ACCESS: u32 = 0xf001f;
pub const WRITE_WATCH_FLAG_RESET: u32 = 1;
pub const PAGE: usize = 4096;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
    pub fn VirtualAllocEx(
        process: Handle,
        address: *mut c_void,
        size: usize,
        kind: u32,
        protect: u32,
    ) -> *mut c_void;
    pub fn VirtualProtectEx(
        process: Handle,
        address: *mut c_void,
        size: usize,
        protect: u32,
        old: *mut u32,
    ) -> i32;
    pub fn VirtualFreeEx(process: Handle, address: *mut c_void, size: usize, kind: u32) -> i32;
    pub fn GetWriteWatch(
        flags: u32,
        base: *mut c_void,
        size: usize,
        addresses: *mut *mut c_void,
        count: *mut usize,
        granularity: *mut u32,
    ) -> u32;
    pub fn ReadProcessMemory(
        process: Handle,
        address: *const c_void,
        buffer: *mut c_void,
        size: usize,
        done: *mut usize,
    ) -> i32;
    pub fn CreateFileMappingW(
        file: Handle,
        security: *mut c_void,
        protect: u32,
        high: u32,
        low: u32,
        name: *const u16,
    ) -> Handle;
    pub fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> Handle;
    pub fn MapViewOfFile(map: Handle, access: u32, high: u32, low: u32, size: usize)
    -> *mut c_void;
    pub fn K32EmptyWorkingSet(process: Handle) -> i32;
    pub fn K32GetProcessMemoryInfo(process: Handle, counters: *mut [u64; 10], size: u32) -> i32;
    pub fn GetCurrentProcess() -> Handle;
    pub fn GetLastError() -> u32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    pub fn NtGetWriteWatch(
        process: Handle,
        flags: u32,
        base: *mut c_void,
        size: usize,
        addresses: *mut *mut c_void,
        count: *mut usize,
        granularity: *mut u32,
    ) -> i32;
    pub fn NtWriteVirtualMemory(
        process: Handle,
        address: *mut c_void,
        bytes: *const c_void,
        count: usize,
        done: *mut usize,
    ) -> i32;
}

/// This process's page faults so far (`PROCESS_MEMORY_COUNTERS.PageFaultCount`).
pub fn page_faults() -> u64 {
    let mut counters = [0u64; 10];
    counters[0] = std::mem::size_of_val(&counters) as u64;
    // SAFETY: `counters` is laid out as PROCESS_MEMORY_COUNTERS (cb, then PageFaultCount at
    // offset 4) and is 80 bytes, the size given.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, 72) };
    if ok == 0 { 0 } else { counters[0] >> 32 }
}

/// A process handle that may be used from any thread.
#[derive(Clone, Copy)]
pub struct Process(pub Handle);

// SAFETY: a process handle is a kernel object reference usable from any thread.
unsafe impl Send for Process {}
// SAFETY: the calls made on it may run concurrently.
unsafe impl Sync for Process {}

impl Process {
    /// Reads `bytes.len()` bytes at `address` of the process.
    pub fn read(self, address: u64, bytes: &mut [u8]) -> bool {
        let mut done = 0usize;
        // SAFETY: `bytes` is writable for its length; the kernel checks the remote range.
        let ok = unsafe {
            ReadProcessMemory(
                self.0,
                address as *const c_void,
                bytes.as_mut_ptr().cast(),
                bytes.len(),
                &mut done,
            )
        };
        ok != 0 && done == bytes.len()
    }

    /// Writes `bytes` at `address` of the process, as psxrs's host does.
    pub fn write(self, address: u64, bytes: &[u8]) -> bool {
        let mut done = 0usize;
        // SAFETY: `bytes` is readable for its length; the kernel checks the remote range.
        let status = unsafe {
            NtWriteVirtualMemory(
                self.0,
                address as *mut c_void,
                bytes.as_ptr().cast(),
                bytes.len(),
                &mut done,
            )
        };
        status >= 0 && done == bytes.len()
    }

    /// The written pages of `[address, address + size)` (their addresses into `out`), reset
    /// when `reset` is set. `Err` holds the NTSTATUS.
    pub fn watch(
        self,
        address: u64,
        size: usize,
        reset: bool,
        out: &mut Vec<u64>,
    ) -> Result<(), i32> {
        let pages = size.div_ceil(PAGE);
        out.clear();
        out.resize(pages.max(1), 0);
        let mut count = out.len();
        let mut granularity = 0u32;
        let flags = if reset { WRITE_WATCH_FLAG_RESET } else { 0 };
        // SAFETY: `out` holds `count` entries the kernel may fill.
        let status = unsafe {
            NtGetWriteWatch(
                self.0,
                flags,
                address as *mut c_void,
                size,
                out.as_mut_ptr().cast(),
                &mut count,
                &mut granularity,
            )
        };
        if status < 0 {
            out.clear();
            return Err(status);
        }
        out.truncate(count);
        Ok(())
    }

    /// Takes every page of the process out of its working set.
    pub fn trim(self) -> bool {
        // SAFETY: the handle is live; the call only changes the working set.
        unsafe { K32EmptyWorkingSet(self.0) != 0 }
    }
}
