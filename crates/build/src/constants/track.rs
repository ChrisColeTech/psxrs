//! Push-model write tracking (docs/12 F2, docs/waves/AUDIT-EXEC.md): one block of shared memory
//! between the host and `lift-image.exe` that says, per 4 KiB guest page, whether the runner's
//! page is **armed** (made read-only by the host after a look; the first write faults into the
//! runner's handler, which disarms it) and whether it is **plain** (committed read-write by the
//! guest, so it may be armed). A page that is not armed was written since its last look, or is
//! not tracked: either way a look reports it written. The runner's side is
//! `lift/runner_c/track.rs`; `lift/tests/runner_track.rs` checks the two layouts agree.

/// The switch: `push` tracks this way; anything else (or unset) keeps the write watch.
pub const SWITCH_ENV: &str = "PSXRS_LIFT_TRACK";
pub const SWITCH_PUSH: &str = "push";
/// The environment variable that names the block for the image.
pub const ENV: &str = "PSXRS_LIFT_MEMORY";
/// The header's first word once the runner has mapped the block and installed its handler.
pub const READY: u64 = 0x4b43_5254_5853_5850;
/// Header: `READY`, then the runner's fault count (u64). The rest is spare.
pub const HEADER_BYTES: usize = 0x1000;
/// Offset of the fault count in the header.
pub const FAULTS: usize = 8;
/// Pages per lock word: the host and the runner change a page's bits and its protection only
/// while holding its stripe's lock, so a page is never armed and writable at once.
pub const STRIPE_PAGES: u64 = 512;
/// 4 KiB pages in the guest window (`WINDOW_SIZE / WATCH_PAGE`).
pub const PAGES: u64 = 0x400_0000;
pub const STRIPES: u64 = PAGES / STRIPE_PAGES;
/// Lock words (u32 each), then the armed and the plain bitmaps (one bit per page).
pub const LOCKS: usize = HEADER_BYTES;
pub const ARMED: usize = LOCKS + STRIPES as usize * 4;
pub const PLAIN: usize = ARMED + (PAGES / 8) as usize;
pub const BLOCK_BYTES: usize = PLAIN + (PAGES / 8) as usize;
/// Hot pages: one found written at this many looks in a row is left unarmed (always reported
/// written, as it would be) for the next `HOT_SKIP` looks of it, so a page rewritten every
/// frame costs no fault and no re-arm.
pub const HOT_HARVESTS: u8 = 4;
pub const HOT_SKIP: u8 = 64;
