pub const PHYSICAL_DEVICE_INDEX: usize = 1;
pub const OUTPUT_DWORDS: usize = 64;
pub const OUTPUT_BYTES: u64 = (OUTPUT_DWORDS * size_of::<u32>()) as u64;
pub const ENTRY_POINT: &std::ffi::CStr = c"main";
pub const APPLICATION_NAME: &std::ffi::CStr = c"psxrs";
pub const SPIRV_MAGIC: u32 = 0x0723_0203;

/// The full-screen copy: RGBA8 in, RGBA8 out, one triangle.
pub const COPY_FORMAT: ash::vk::Format = ash::vk::Format::R8G8B8A8_UNORM;
pub const COPY_TEXEL_BYTES: u64 = 4;
pub const COPY_VERTICES: u32 = 3;
