//! `PSXRS_LIFT_SAMPLE`: where chosen guest threads spend their time, sampled from the host
//! (`cli/lift_run/lift_protocol/sampler.rs`).

/// The switch: the guest thread ids to sample, comma-separated (`PSXRS_LIFT_SAMPLE=1,104`).
pub const ENV: &str = "PSXRS_LIFT_SAMPLE";
/// One sample of each chosen thread per tick.
pub const TICK_MICROS: u32 = 1000;
/// A row of the report covers this long, like `PSXRS_LIFT_PROGRESS`'s counts.
pub const ROW_MS: u64 = 10_000;
/// How many places a row names per thread.
pub const TOP: usize = 20;
/// How often, in ticks, threads not yet found are looked for again.
pub const RESCAN_TICKS: u64 = 1000;
/// Guest thread ids run below this (`LX_THREADS`, `lift/runner_c.rs`).
pub const GUEST_THREADS: u64 = 256;
/// Where a 64-bit TEB keeps its first 64 TLS slots (`TlsSlots`, winternl.h).
pub const TEB_TLS_SLOTS: u64 = 0x1480;
pub const TLS_SLOTS: usize = 64;
/// The runner's TLS value for a guest thread is a `ThreadContext`: its guest id, then its `Cpu`.
pub const CONTEXT_BYTES: usize = 16;
/// PE facts for reading the image's COFF symbol table (the PE/COFF specification).
pub const PE_OFFSET_AT: usize = 0x3c;
pub const PE_SIGNATURE: &[u8; 4] = b"PE\0\0";
pub const COFF_HEADER_BYTES: usize = 20;
pub const PE32_PLUS_MAGIC: u16 = 0x20b;
pub const IMAGE_BASE_AT: usize = 24;
pub const SECTION_BYTES: usize = 40;
pub const SYMBOL_BYTES: usize = 18;
/// A section that holds code (`IMAGE_SCN_CNT_CODE`, `IMAGE_SCN_MEM_EXECUTE`).
pub const SECTION_CODE: u32 = 0x20 | 0x2000_0000;
/// Symbol storage classes kept: external and static.
pub const CLASS_EXTERNAL: u8 = 2;
pub const CLASS_STATIC: u8 = 3;
/// A lifted function's symbol: `f_` and its guest address in hex.
pub const LIFTED_PREFIX: &str = "f_";
