mod encoding;

pub use encoding::*;

/// Generated from `data/gfx7_opcodes.tsv` by `build.rs`.
pub mod opcodes {
    include!(concat!(env!("OUT_DIR"), "/opcodes.rs"));
}

pub const DWORD_BYTES: usize = 4;
pub const BUFFER_DESCRIPTOR_DWORDS: usize = 4;
pub const SLICE_WORKGROUP_SIZE: [u32; 3] = [64, 1, 1];
pub const SLICE_WAVE_SIZE: u32 = 64;
pub const STORAGE_DESCRIPTOR_SET: u32 = 0;
pub const SPIRV_MAJOR: u8 = 1;
pub const SPIRV_MINOR: u8 = 3;

pub const ERROR_WAVE64_ONLY: &str = "a compute shader requires wave size 64";
pub const ERROR_WORKGROUP: &str = "a compute shader requires a 64 x 1 x 1 workgroup";
pub const ENTRY_POINT: &str = "main";

pub const FIELD_INSTRUCTION: &str = "instruction";
pub const FIELD_CLASS: &str = "instruction class";
pub const FIELD_LITERAL: &str = "literal constant";
pub const FIELD_PADDING: &str = "padding";
pub const FIELD_OPERAND: &str = "operand";
pub const FIELD_REGISTER: &str = "register";
pub const FIELD_OPCODE: &str = "opcode";
pub const FIELD_MODIFIERS: &str = "modifiers";
pub const FIELD_RESOURCE: &str = "resource descriptor";
pub const FIELD_EXPORT: &str = "export target";
pub const FIELD_FLAGS: &str = "flags";
pub const FIELD_INTERPOLATION: &str = "interpolation";
