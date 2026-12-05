//! VideoOut's numbers: limits, error codes, event ids, and the output mode the port reports.
//! reference-matched: shadPS4Plus `videoout/videoout_error.h:8-34` (error codes),
//! `buffer.h:12-13` (16 buffers, 4 groups), `video_out.h:47-61` (event ids: the queue carries
//! the internal ids 6 and 7, the title reads 0 and 1), `video_out.h:20, 86-96` (refresh-rate code
//! 3 for 59.94 Hz, a 50-inch screen), `driver.cpp:59-66` (the only handle is 1).
//! The 1920 x 1080 mode is the base console's output mode; shadPS4 reports its configured window.

pub(crate) const LIBRARY: &str = "libSceVideoOut";
pub(crate) const HANDLE: u64 = 1;
pub(crate) const BUFFERS: usize = 16;
pub(crate) const GROUPS: usize = 4;

pub(crate) const INVALID_VALUE: u64 = 0x8029_0001;
pub(crate) const INVALID_ADDRESS: u64 = 0x8029_0002;
pub(crate) const INVALID_PITCH: u64 = 0x8029_0004;
pub(crate) const INVALID_TILING_MODE: u64 = 0x8029_0007;
pub(crate) const INVALID_ASPECT_RATIO: u64 = 0x8029_0008;
pub(crate) const RESOURCE_BUSY: u64 = 0x8029_0009;
pub(crate) const INVALID_INDEX: u64 = 0x8029_000a;
pub(crate) const INVALID_HANDLE: u64 = 0x8029_000b;
pub(crate) const INVALID_EVENT_QUEUE: u64 = 0x8029_000c;
pub(crate) const INVALID_EVENT: u64 = 0x8029_000d;
pub(crate) const NO_EMPTY_SLOT: u64 = 0x8029_000f;
pub(crate) const SLOT_OCCUPIED: u64 = 0x8029_0010;
pub(crate) const FLIP_QUEUE_FULL: u64 = 0x8029_0012;

/// The ids a queue's VideoOut events carry, and the ids `sceVideoOutGetEventId` answers.
pub(crate) const EVENT_FLIP: u64 = 0x6;
pub(crate) const EVENT_VBLANK: u64 = 0x7;
pub(crate) const PUBLIC_FLIP: u64 = 0;
pub(crate) const PUBLIC_VBLANK: u64 = 1;

pub(crate) const WIDTH: u32 = 1920;
pub(crate) const HEIGHT: u32 = 1080;
/// The 2160p mode a PS5 title that doesn't detect the display's resolution is always told of
/// (`video_out_display`).
pub(crate) const UHD_WIDTH: u32 = 3840;
pub(crate) const UHD_HEIGHT: u32 = 2160;
/// param.json `attribute3` bit 2: the title detects the display's resolution. reference-matched:
/// rps5e `ps5hle/videoout/exports.rs:121-166`.
pub(crate) const RESOLUTION_DETECTION: u32 = 1 << 2;
pub(crate) const REFRESH_59_94: u64 = 3;
pub(crate) const SCREEN_INCHES: f32 = 50.0;
/// Set to 1: a CPU flip completes only once presented, after the work submitted before it.
pub(crate) const CPU_FLIP_IN_ORDER_ENV: &str = "PSXRS_CPU_FLIP_IN_ORDER";
/// One vblank at 59.94 Hz, in nanoseconds.
pub(crate) const VBLANK_NANOS: u64 = 16_683_350;

pub(crate) const BUS_MAIN: u64 = 0;
pub(crate) const TILING_LINEAR: i32 = 1;
pub(crate) const ATTRIBUTE_BYTES: usize = 40;
pub(crate) const LABEL_PAGE: u64 = 0x4000;
