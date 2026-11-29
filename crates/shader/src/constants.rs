pub const DWORD_BYTES: usize = 4;
pub const BUFFER_DESCRIPTOR_DWORDS: usize = 4;
pub const SLICE_WORKGROUP_SIZE: [u32; 3] = [64, 1, 1];
pub const SLICE_WAVE_SIZE: u32 = 64;
pub const STORAGE_DESCRIPTOR_SET: u32 = 0;
pub const SPIRV_MAJOR: u8 = 1;
pub const SPIRV_MINOR: u8 = 3;

pub const ERROR_COMPUTE_ONLY: &str = "the shader slice supports only compute metadata";
pub const ERROR_WAVE64_ONLY: &str = "the shader slice requires wave size 64";
pub const ERROR_WORKGROUP: &str = "the shader slice requires a 64 x 1 x 1 workgroup";
pub const ENTRY_POINT: &str = "main";
