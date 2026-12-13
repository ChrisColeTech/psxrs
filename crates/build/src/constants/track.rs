//! Push-model write tracking (docs/12 F2, docs/waves/AUDIT-EXEC.md): one block of shared memory
//! between the host and `lift-image.exe` that says, per 4 KiB guest page, whether the runner's
//! page is **armed** (made read-only by the host after a look; the first write faults into the
//! runner's handler, which disarms it) and whether it is **plain** (committed read-write by the
//! guest, so it may be armed). A page that is not armed was written since its last look, or is
//! not tracked: either way a look reports it written. The runner's side is
//! `lift/runner_c/track.rs`; `lift/tests/runner_track.rs` checks the two layouts agree.
//! The block is Windows-only: the macOS host tracks dirty pages with `mprotect` in-process
//! (docs/13 §3.3, `services/platform/page_guard.rs`), with the switch, the hot-page counts and
//! its page and stripe sizes here.

/// The switch: tracking by page protection is the default; `watch` keeps the write watch (the
/// F2 correctness run passed with 0 watch-check disagreements, AUDIT-EXEC.md). On macOS, `off`
/// runs with no write watch (every look "unknown", as before M7 §28).
pub const SWITCH_ENV: &str = "PSXRS_LIFT_TRACK";
#[cfg(windows)]
pub const CHECKED_RELEASE: &str = "PSXRS_CHECKED_RELEASE";
#[cfg(windows)]
pub const SWITCH_WATCH: &str = "watch";
#[cfg(not(windows))]
pub const SWITCH_OFF: &str = "off";
/// Guest memory as shared sections (docs/12 F3) is the default since its check run; `off` keeps
/// the runner's private reservation. The image reads the same variable from the environment it
/// inherits.
#[cfg(windows)]
pub const VIEWS_ENV: &str = "PSXRS_LIFT_VIEWS";
#[cfg(windows)]
pub const VIEWS_OFF: &str = "off";
/// The environment variable that names the block for the image.
#[cfg(windows)]
pub const ENV: &str = "PSXRS_LIFT_MEMORY";
/// The header's first word once the runner has mapped the block and installed its handler.
#[cfg(windows)]
pub const READY: u64 = 0x4b43_5254_5853_5850;
/// Header: `READY`, then the runner's fault count (u64). The rest is spare.
#[cfg(windows)]
pub const HEADER_BYTES: usize = 0x1000;
/// Offset of the fault count in the header.
#[cfg(windows)]
pub const FAULTS: usize = 8;
/// Pages per lock word: the host and the runner change a page's bits and its protection only
/// while holding its stripe's lock, so a page is never armed and writable at once.
#[cfg(windows)]
pub const STRIPE_PAGES: u64 = 512;
/// 4 KiB pages in the largest guest window (`WINDOW_SIZE / WATCH_PAGE`). The block is backed by
/// the paging file and its pages are touched only as the guest uses them.
#[cfg(windows)]
pub const PAGES: u64 = 0x1000_0000;
#[cfg(windows)]
pub const STRIPES: u64 = PAGES / STRIPE_PAGES;
/// Lock words (u32 each), then the armed and the plain bitmaps (one bit per page).
#[cfg(windows)]
pub const LOCKS: usize = HEADER_BYTES;
#[cfg(windows)]
pub const ARMED: usize = LOCKS + STRIPES as usize * 4;
#[cfg(windows)]
pub const PLAIN: usize = ARMED + (PAGES / 8) as usize;
/// Shared guest memory (docs/12 F3): which pages have a view, and the log of views.
#[cfg(windows)]
pub const MAPPED: usize = PLAIN + (PAGES / 8) as usize;
#[cfg(windows)]
pub const LOG: usize = MAPPED + (PAGES / 8) as usize;
/// Header words of the view log: entries written (u64), a generation bumped after every change
/// (u64), and the generation the host has caught up with (u64): the runner closes a dead view's
/// section handle only once the host has seen it die.
#[cfg(windows)]
pub const LOG_COUNT: usize = 16;
#[cfg(windows)]
pub const LOG_GENERATION: usize = 24;
#[cfg(windows)]
pub const LOG_SEEN: usize = 32;
/// Header word set to 1 once the runner keeps guest memory as logged sections.
#[cfg(windows)]
pub const VIEWS: usize = 40;
/// One entry: guest address, size, offset in its section, the runner's section handle (0 once
/// the view is gone), the generation it went at, and a serial number that differs for every
/// view an entry has held (u64 each). A dead entry is reused once the host has seen it die.
#[cfg(windows)]
pub const LOG_ENTRY_BYTES: usize = 48;
/// GTA VI holds about 50,000 views after its start-up and its story load's streaming took the
/// old 65,536 (n3, 702.7 s: every commit refused, its AMM maps with them, the load held for
/// good). The block's pages are touched only as entries are used.
#[cfg(windows)]
pub const LOG_ENTRIES: usize = 0x4_0000;
/// The stripe summary (docs/waves/FLWIN.md C4): one bit per stripe, set by a look only while it
/// holds the stripe's lock and finds every page of the stripe armed, and cleared before any page
/// of the stripe is disarmed or made writable (the runner's fault, its commits and protections,
/// the host's own writes). A look passes a stripe whose bit is set without walking it: none of
/// its pages was written since. The block starts zeroed, so every stripe starts walked.
#[cfg(windows)]
pub const CLEAN: usize = LOG + LOG_ENTRIES * LOG_ENTRY_BYTES;
#[cfg(windows)]
pub const BLOCK_BYTES: usize = CLEAN + (STRIPES / 8) as usize;
/// Hot pages: one found written at this many looks in a row is left unarmed (always reported
/// written, as it would be) for the next `HOT_SKIP` looks of it, so a page rewritten every
/// frame costs no fault and no re-arm. Both hosts.
pub const HOT_HARVESTS: u8 = 4;
pub const HOT_SKIP: u8 = 64;
/// macOS (docs/13 §3.3, "Dirty pages"): the tracker's page is the host's 16 KiB page, the unit
/// `mprotect` changes (the guest's 4 KiB `WATCH_PAGE` can't be protected alone), as a shift.
#[cfg(not(windows))]
pub const GUARD_PAGE_SHIFT: u32 = 14;
/// macOS: pages per stripe lock. A page's bits and its protection change only under its
/// stripe's lock, so it is never armed and writable at once (the Windows block's rule).
#[cfg(not(windows))]
pub const GUARD_STRIPE_PAGES: u64 = 512;
/// The most ranges the macOS tracker remembers as clean before it forgets them all
/// (`single_process/access/track_clean.rs`).
#[cfg(not(windows))]
pub const CLEAN_RANGES: usize = 1 << 16;
