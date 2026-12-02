//! The block the host and the guest share (a named section): where the watched area is, the
//! writers' pause handshake, and one command slot for work the guest must do itself.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use crate::sys;

pub const MAX_WRITERS: usize = 64;

#[repr(C)]
pub struct Control {
    /// The guest's address of the watched area, and its size, once it is ready.
    pub area: AtomicU64,
    pub area_size: AtomicU64,
    /// Odd while the writers must stop; each stopped writer adds one to `parked`.
    pub pause: AtomicU32,
    pub parked: AtomicU32,
    pub quit: AtomicU32,
    /// Writers to start, and the store kind (`kinds::Kind`; 255 is a random kind per store).
    pub writers: AtomicU32,
    pub kind: AtomicU32,
    /// Pauses between stores: up to this many spin loops.
    pub jitter: AtomicU32,
    /// A command for the guest: 0 none; the guest sets `done` when it has finished.
    pub command: AtomicU32,
    pub argument: AtomicU64,
    pub result: AtomicU64,
    pub done: AtomicU32,
    pub reserve_ns: AtomicU64,
    /// 1: reserve without `MEM_WRITE_WATCH`, as today's runner does.
    pub plain: AtomicU32,
    /// The guest's page faults during its last `COMMAND_TOUCH`.
    pub faults: AtomicU64,
    pub stores: [AtomicU64; MAX_WRITERS],
}

pub const COMMAND_STORE: u32 = 1;
pub const COMMAND_TOUCH: u32 = 2;
pub const COMMAND_RESET: u32 = 3;

pub fn name(id: u32) -> Vec<u16> {
    format!("Local\\psxrs-writewatch-{id}")
        .encode_utf16()
        .chain(Some(0))
        .collect()
}

/// Creates (`create`) or opens the section named for `id`, mapped in this process.
pub fn map(id: u32, create: bool) -> Option<&'static Control> {
    let name = name(id);
    let size = std::mem::size_of::<Control>() as u32;
    // SAFETY: the name is NUL-terminated; a null file handle asks for a paging-file section.
    let handle = unsafe {
        if create {
            sys::CreateFileMappingW(
                -1isize as sys::Handle,
                std::ptr::null_mut(),
                sys::PAGE_READWRITE,
                0,
                size,
                name.as_ptr(),
            )
        } else {
            sys::OpenFileMappingW(sys::FILE_MAP_ALL_ACCESS, 0, name.as_ptr())
        }
    };
    if handle.is_null() {
        return None;
    }
    // SAFETY: the section is at least `size` bytes; the view lives until the process ends.
    let view = unsafe { sys::MapViewOfFile(handle, sys::FILE_MAP_ALL_ACCESS, 0, 0, size as usize) };
    if view.is_null() {
        return None;
    }
    // SAFETY: a new section is zeroed, which is a valid `Control` (atomics only), and it is
    // aligned to a page.
    Some(unsafe { &*(view as *const Control) })
}

impl Control {
    /// Stops every writer after its current store and waits until all have stopped.
    pub fn stop_writers(&self) {
        self.parked.store(0, Ordering::SeqCst);
        self.pause.fetch_add(1, Ordering::SeqCst);
        let want = self.writers.load(Ordering::SeqCst);
        while self.parked.load(Ordering::SeqCst) < want {
            std::hint::spin_loop();
        }
    }

    pub fn start_writers(&self) {
        self.pause.fetch_add(1, Ordering::SeqCst);
    }

    /// Runs one command in the guest and returns its result.
    pub fn run(&self, command: u32, argument: u64) -> u64 {
        self.done.store(0, Ordering::SeqCst);
        self.argument.store(argument, Ordering::SeqCst);
        self.command.store(command, Ordering::SeqCst);
        while self.done.load(Ordering::SeqCst) == 0 {
            std::hint::spin_loop();
        }
        self.result.load(Ordering::SeqCst)
    }
}
