//! The memory a console gives a title, where the source's metadata decides it.
//! reference-matched: rps5e `crates/ps5hle/src/memory.rs:35-47,104-113` (13.5 GiB of the PS5's
//! 16 GiB go to the title; the flexible pool is carved out of them, 1 GiB unless `param.json`'s
//! `kernel.flexibleMemorySize` says otherwise; the rest is direct memory).

/// The kernel's page size: memory sizes are whole numbers of these.
pub const KERNEL_PAGE: u64 = 0x4000;

/// Physical memory a PS5 gives the title: flexible plus direct.
pub const PS5_TITLE_BYTES: u64 = 13_824 << 20;

/// The PS5 flexible pool when the title's `param.json` names no size.
pub const PS5_DEFAULT_FLEXIBLE_BYTES: u64 = 1 << 30;
