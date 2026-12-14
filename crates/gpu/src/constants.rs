pub mod cache;
pub mod compute_record;
pub mod descriptors;
pub mod dispatch_cost;
pub mod draw_record;
pub mod draw_trace;
pub mod gfx10;
pub mod gfx10_dispatch;
pub mod gfx10_draw;
pub mod objects;
pub mod opcodes;
pub mod overlap;
pub mod prepare;
pub mod present;
pub mod producer_trace;
pub use prepare::{
    DESCRIPTOR_SPAN_BYTES, PREPARE_SCRATCH_BYTES, PROGRAM_WATCH_BYTES, READ_PLAN_RANGE,
};
pub mod registers;
pub mod tiling;
pub mod timestamps;

pub const PHYSICAL_DEVICE_INDEX: usize = 1;
/// A run's GPU by PCI bus, in hex as `nvidia-smi` writes it ("02", "04"); bus 04 when unset.
/// Windows-only: the Mac has no PCI buses and selects its single integrated GPU instead
/// (docs/13 §4.2).
#[cfg(not(target_os = "macos"))]
pub const GPU_BUS_ENV: &str = "PSXRS_GPU_BUS";
#[cfg(not(target_os = "macos"))]
pub const DEFAULT_GPU_BUS: u32 = 0x04;
pub const OUTPUT_DWORDS: usize = 64;
pub const OUTPUT_BYTES: u64 = (OUTPUT_DWORDS * size_of::<u32>()) as u64;
pub const ENTRY_POINT: &std::ffi::CStr = c"main";
pub const APPLICATION_NAME: &std::ffi::CStr = c"psxrs";
pub const SPIRV_MAGIC: u32 = 0x0723_0203;

/// The name the GPU stack's refusals carry.
pub const HOST: &str = "gpu";
pub const HOST_FPS: u32 = 60;
/// The fps limit waits in high-resolution sleeps of at most this long: a condition variable's
/// timeout follows the system timer, and its waits ended up to 1.5 ms late, which put Neptunia's
/// frames on a half-millisecond grid at about 17 ms (X9-NEP).
pub const PACING_SLICE_MICROS: u64 = 4_000;
/// How many of a run's first flips `PSXRS_X6_FRAME_DUMP` writes.
pub const FRAME_DUMP_LIMIT: u64 = 8;
/// A developer's setting: which flips it writes instead, `<the first>:<how many apart>`, both
/// counted from the run's start. And the most it then writes.
pub const FRAME_DUMP_FLIPS_ENV: &str = "PSXRS_X6_FRAME_DUMP_FLIPS";
pub const FRAME_DUMP_FLIPS_LIMIT: u64 = 60;
/// A developer's setting: the first submission whose drawn targets are written (as
/// `submit-<n>-<address>.png`), instead of the run's first; `FRAME_DUMP_LIMIT` of them.
pub const FRAME_DUMP_SUBMITS_ENV: &str = "PSXRS_X6_FRAME_DUMP_SUBMITS";
/// A developer's switch: a draw the renderer refuses is printed and left out, not a stop.
pub const DRAW_SURVEY_ENV: &str = "PSXRS_X6_DRAW_SURVEY";
/// A developer's switch: every draw is printed as the device is given it.
pub const DRAW_LOG_ENV: &str = "PSXRS_X6_DRAW_LOG";
/// A developer's switch: each guest program is written, once per hash, as the bytes read (its
/// code and its binary-info record), so an ISA listing can be made from it offline.
pub const PROGRAM_DUMP_ENV: &str = "PSXRS_DIAG_PROGRAM_DUMP";
/// A developer's switch: what the PS5's queue has done is printed as it goes.
pub const GFX10_COUNTS_ENV: &str = "PSXRS_GFX10_COUNTS";
/// An auditor's switch (READS.md (g)): a PS4 texture the write watch calls unchanged is still
/// read and compared, and any difference is counted, instead of being skipped.
pub const WATCH_CHECK_ENV: &str = "PSXRS_WATCH_CHECK";

/// The most the textures kept between draws may hold: the host copies of the guest bytes they
/// were made from, and their images' device memory (`render/texture_room.rs`).
pub const TEXTURE_CACHE_BYTES: u64 = 2 << 30;
/// The texture bytes a submission's read cache keeps before it starts again (a repeat read
/// with no write since costs nothing; a cache bigger than this is not worth the host memory).
pub const TEXTURE_READ_CACHE_BYTES: usize = 512 << 20;
/// The most staging bytes one submit of new textures copies (`texture_batch.rs`).
pub const TEXTURE_UPLOAD_CHUNK_BYTES: usize = 256 << 20;
/// Kept tables' new textures are read (and made on the device) at this many bytes a second at
/// most, in bursts of at most `TABLE_TEXTURE_BURST_BYTES` (`renderer/kept_budget.rs`). o12 read
/// and made 4.6 GB in 13.6 s at once (about 3 s a GB): this keeps the work under half the time
/// and a burst under about 100 ms, so the game keeps flipping (lead, 2026-12-06).
pub const TABLE_TEXTURE_BYTES_PER_SECOND: u64 = 160 << 20;
pub const TABLE_TEXTURE_BURST_BYTES: u64 = 32 << 20;
/// The device memory blocks textures' images are cut from (`resources/image_blocks.rs`).
pub const IMAGE_BLOCK_BYTES: u64 = 256 << 20;
/// The most bytes of vertex streams kept between draws for the write watch (READS.md (g)); a
/// full cache drops its least used until it is down to three quarters of this.
pub const STREAM_CACHE_BYTES: usize = 1 << 30;
/// Every this many sends, the kept streams no draw used in the last this many are let go
/// (`renderer/kept_streams_age.rs`): a few seconds of a busy scene's sends.
pub const STREAM_KEPT_SENDS: u64 = 1024;
/// The device's copies of kept streams (BATCH.md, W-BATCH (c)) are cut from blocks of device
/// memory of this many bytes, one allocation each; a larger stream has a block of its own.
pub const STREAM_BLOCK_BYTES: u64 = 64 << 20;
/// The uploads of those copies (`render/stream_uploads.rs`) read their bytes from staging
/// buffers of this many bytes, a larger stream from one of its own; and at most this many sets
/// of uploads are in flight before the oldest is waited for.
pub const STREAM_STAGING_BYTES: u64 = 4 << 20;
pub const STREAM_UPLOAD_SETS: usize = 8;
/// The fewest copies of kept streams the device holds before it lets go of those whose bytes
/// nothing else holds; then again each time the count doubles (`render/stream_prune.rs`).
pub const STREAM_PRUNE_LEAST: usize = 256;
/// A kept texture is compared with memory in blocks of this many bytes, each read into one
/// buffer and compared before the next is read.
pub const TEXTURE_BLOCK_BYTES: usize = 256 << 10;

/// The most programs, and the most fetch shaders, kept with the guest bytes they came from.
/// A program spans at most 128 KB, so that is at most 128 MB each.
pub const KEPT_PROGRAMS: usize = 1024;
/// The most compiled modules kept, and the most that are fitted to a pipeline.
pub const KEPT_MODULES: usize = 4096;
/// The most PS5 programs kept compiled, each with its whole compile input.
pub const KEPT_GFX10_MODULES: usize = 1024;

/// What measuring keeps of one submit at most: the places it read (and as many textures), and
/// the ranges that the executor wrote. And the most pixel programs a line lists.
pub const MEASURED_PLACES: usize = 1 << 15;
pub const MEASURED_WRITES: usize = 1 << 14;
pub const MEASURED_PROGRAMS: usize = 1024;

/// What ends a batch of recorded draws when it has this many draws, samplers, images with
/// memory of their own, or bytes. Devices allow at least 4,000 samplers and 4,096 memory
/// allocations, and one draw adds at most 64 of each. 16 draws, not 128: the device starts on
/// a buffer's draws while the rest are still read, so a wait or an end-of-pipe write finds at
/// most 16 left to finish (Neptunia combat: end-of-pipe waits 0.97 → 0.25 s in 10 s, the
/// interpreter 10.5 → 9.9 ms a frame; X9-PRESENT). On macOS 128: a batch's end ends its
/// render pass, and a tile GPU loads and stores every attachment at each pass (First Light's
/// pier began 94 of its 170 passes a frame at a batch's start; 16 → 128 took its median frame
/// from 142 to 135 ms).
#[cfg(not(target_os = "macos"))]
pub const BATCH_DRAWS: usize = 16;
#[cfg(target_os = "macos")]
pub const BATCH_DRAWS: usize = 128;
pub const BATCH_SAMPLERS: usize = 1024;
pub const BATCH_IMAGES: usize = 256;
pub const BATCH_BYTES: u64 = 256 << 20;
/// The most bytes of images for parts of targets kept between batches for later parts (32 of
/// a 1920 x 1080 target's at four bytes a texel).
pub const KEPT_PART_BYTES: u64 = 256 << 20;
/// What a buffer for draws' data is made with at least: draw memory grows by these.
pub const DRAW_CHUNK_BYTES: u64 = 32 << 20;
/// The most bytes of draw buffers kept after a batch: the most it has needed (its high-water
/// mark) up to this. Only a draw larger than a chunk can take a batch past it. Past it, the
/// last buffers are freed when the batch ends, and made again by the next batch that needs
/// them.
pub const KEPT_DRAW_BYTES: u64 = BATCH_BYTES + DRAW_CHUNK_BYTES;
/// A batch is also full when its draws have taken this many bytes of draw buffers, counting
/// the unused tail of each chunk: its last draw then needs at most one chunk more, which is
/// kept.
pub const FULL_DRAW_BYTES: u64 = KEPT_DRAW_BYTES - DRAW_CHUNK_BYTES;

/// The most memory that buffers kept for draws' reads may hold, counted by their capacity.
pub const READ_POOL_BYTES: usize = 256 << 20;
/// And the most buffers it keeps. Sized for First Light's heavy pier frame (FLWIN-SPEED C3):
/// about 2,700 draws and 25,000 takes a frame, about 10 a draw, and up to 640 queued draws
/// (`recorder.rs`) hold theirs until they are recorded, so about 6,400 are out at once and as
/// many come back together. 256 kept made most takes allocate and most returns free.
pub const READ_POOL_BUFFERS: usize = 16_384;
/// The least capacity the pool makes or keeps: smaller buffers are size class 6 (64 bytes).
pub const READ_POOL_SMALLEST: usize = 64;

/// The full-screen copy: RGBA8 in, RGBA8 out, one triangle.
pub const COPY_FORMAT: ash::vk::Format = ash::vk::Format::R8G8B8A8_UNORM;
pub const COPY_TEXEL_BYTES: u64 = 4;
pub const COPY_VERTICES: u32 = 3;

/// The GDS, the compute units' shared data share: 64 KiB (shadPS4 `buffer_cache.cpp:26`,
/// `GDS_BUFFER_SIZE`). One storage buffer, kept on the device across dispatches.
pub const GDS_BYTES: u64 = 64 * 1024;
