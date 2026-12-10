//! The guest memory the device holds imported now (`VK_EXT_external_memory_host`): how many
//! imports and their bytes, and the most bytes held at once since it was last asked. MoltenVK
//! makes every live allocation resident for every submission, so these bytes are what each
//! command buffer asks the kernel to wire (docs/waves/M7.md §29.1). For a developer's progress
//! line.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HostImports {
    pub live: u64,
    pub bytes: u64,
    pub most_bytes: u64,
}

static LIVE: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static MOST: AtomicU64 = AtomicU64::new(0);

/// An import of `bytes` was made.
pub(crate) fn made(bytes: u64) {
    LIVE.fetch_add(1, Ordering::Relaxed);
    let now = BYTES.fetch_add(bytes, Ordering::Relaxed) + bytes;
    MOST.fetch_max(now, Ordering::Relaxed);
}

/// An import of `bytes` was freed.
pub(crate) fn freed(bytes: u64) {
    LIVE.fetch_sub(1, Ordering::Relaxed);
    BYTES.fetch_sub(bytes, Ordering::Relaxed);
}

/// What is held now, and the most held since the last call.
pub fn take_host_imports() -> HostImports {
    let bytes = BYTES.load(Ordering::Relaxed);
    HostImports {
        live: LIVE.load(Ordering::Relaxed),
        bytes,
        most_bytes: MOST.swap(bytes, Ordering::Relaxed).max(bytes),
    }
}
