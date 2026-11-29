pub const PHYSICAL_DEVICE_INDEX: usize = 1;
pub const OUTPUT_DWORDS: usize = 64;
pub const OUTPUT_BYTES: u64 = (OUTPUT_DWORDS * size_of::<u32>()) as u64;
pub const ENTRY_POINT: &std::ffi::CStr = c"main";
pub const APPLICATION_NAME: &std::ffi::CStr = c"psxrs-x3";
