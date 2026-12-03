//! Native probe addresses, sizes, and environment names.

pub mod access;

pub const PROBE_ENV: &str = "PSXRS_NATIVE_PROBE";
pub const RESERVATION_BYTES: usize = 64 * 1024 * 1024;
pub const PS4_LOW_BASE: u64 = 0x0040_0000;
pub const PS4_HIGH_BASE: u64 = 0x00FC_0000_0000;
pub const PS5_EBOOT_BASE: u64 = 0x0008_0000_0000;
pub const RED_ZONE_BYTES: u64 = 128;
pub const SYNTHETIC_EXCEPTION_FRAME_BYTES: u64 = 512;
pub const TLS_FIELD_INDEX: usize = 3;
pub const TLS_EXPECTED_VALUE: u64 = 0xC0DE_5A17_D15C_A11E;
pub const MODULE_MAGIC: &[u8; 8] = b"PSXNAT3\0";
pub const MODULE_HEADER_BYTES: usize = 28;
pub const SEGMENT_HEADER_BYTES: usize = 32;
pub const MAX_MODULES: usize = 1_024;
pub const MAX_SEGMENTS: usize = 4_096;
pub const MIN_GUEST_STACK: usize = 64 * 1024;
pub const MAX_GUEST_STACK: usize = 64 * 1024 * 1024;
pub const MAX_GUEST_THREADS: usize = 256;
pub const NATIVE_EXEC_ENV: &str = "PSXRS_NATIVE_EXEC";
