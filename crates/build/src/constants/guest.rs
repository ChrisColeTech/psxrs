//! Where the lift runner puts what the process starts with (`lift/runner.rs` builds it at the
//! bottom of the main stack area; `lift/tests/runner.rs` checks the two stay in step).

/// The largest guest window a package maps (`LX_GUEST_SIZE`, from its manifest's
/// `runtime.guest`): the PS5's 1 TiB; a PS4 package maps 256 GiB. The host's mirror, write
/// watch and tracking block cover this much, whatever the package (W-ABI).
#[cfg(windows)]
pub const WINDOW_SIZE: u64 = 0x100_0000_0000;
/// Where the runner reserves the guest window (`lx_guest_base`, a link-time value): 1 TiB up,
/// clear of the image, its parts and the system's DLLs (LIFT-SPEED item 2). The PS5 span reaches
/// 9.5 TiB.
pub const BASE: u64 = 0x100_0000_0000;
/// The page the write watch reports by (`GetWriteWatch`'s granularity on x86-64 Windows).
#[cfg(windows)]
pub const WATCH_PAGE: u64 = 0x1000;
/// The most pages the host's write-watch tracker remembers before it starts over (16 MB of
/// entries at most); a look older than the start-over is never "unchanged".
#[cfg(windows)]
pub const WATCH_REMEMBERED: usize = 1 << 20;
/// The tracker keeps the newest report that listed each block of this many pages, so a look
/// passes a block nothing listed since its stamp with one compare (`write_watch_blocks.rs`).
#[cfg(windows)]
pub const WATCH_BLOCK_PAGES: u64 = 64;
/// And the newest for each span of this many blocks (16 MiB of pages), so a look over hundreds
/// of megabytes passes a span with one compare instead of its 64 blocks (docs/waves/FLWIN.md
/// C4).
#[cfg(windows)]
pub const WATCH_SPAN_BLOCKS: u64 = 64;
/// One draw's looks whose pages are at most this many pages apart share one write-watch report
/// over their union (`write_watch_many.rs`). Neptunia combat (BATCH.md S7c-1): 66.7% of looks
/// overlap the previous one, 73.9% are within 64 pages, 77% within 256; 64 more pages cost a
/// report 0.2-0.45 us against 1.89 us for a second call, 256 about as much as the call.
#[cfg(windows)]
pub const WATCH_MERGE_GAP_PAGES: u64 = 64;
/// The runner's mapping granule: `MAP` places whole pages of this size (`map_place` in
/// `lift/runner_transport_c/mappings.rs`).
#[cfg(windows)]
pub const MAP_PAGE: u64 = 0x4000;
/// Layout changes (`MAP`, `UNMAP`, `PROTECT`) the tracker keeps by range; past this the older
/// half goes, and a look from before them is "changed".
#[cfg(windows)]
pub const WATCH_MOVED_KEPT: usize = 4096;
/// A range the device wrote of more pages than this (16 MiB) is recorded as one changed range,
/// not page by page (`write_watch_device.rs`): a full wave log names every imported range.
#[cfg(windows)]
pub const WATCH_DEVICE_PAGES: u64 = 4096;
/// Maximum retained write-watch output allocation, in bytes (not number of pages).
#[cfg(windows)]
pub const WATCH_SCRATCH_BYTES: usize = 1 << 20;
/// The main stack area's base in the guest (`LX_STACK`).
pub const STACK_BASE: u64 = 0x3_0000_0000;
/// Where the last thread's stack starts: the runner has 256 threads (`LX_THREADS`), the first at
/// `STACK_BASE`, and their stacks are 64 MiB apart (`LX_STACK_STRIDE`).
pub const LAST_STACK: u64 = STACK_BASE + 254 * 0x400_0000;
/// The program name's offset in the stack area; the entry argument block follows 0x20 later:
/// the count, then the argument vector.
pub const PARAMETERS_OFFSET: u64 = 0x100;
/// The process is started with its name only.
pub const ARGUMENT_COUNT: u32 = 1;
/// The guest address of `argv[0]`'s slot.
pub const ARGUMENT_VECTOR: u64 = STACK_BASE + PARAMETERS_OFFSET + 0x20 + 8;
