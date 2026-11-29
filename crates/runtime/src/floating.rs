/// Power-on MXCSR value: all exceptions masked, round-to-nearest-even.
pub const MXCSR_RESET: u32 = 0x1f80;
pub const MXCSR_STATUS: u32 = 0x003f;
pub const MXCSR_DAZ: u32 = 1 << 6;
pub const MXCSR_MASKS: u32 = 0x1f80;
pub const MXCSR_ROUNDING: u32 = 0x6000;
pub const MXCSR_FTZ: u32 = 1 << 15;

/// One architectural YMM register. XMM aliases bytes 0..16.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C, align(32))]
pub struct Ymm {
    pub bytes: [u8; 32],
}

/// Portable x87 register representation. `significand` includes the explicit integer bit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct X87Register {
    pub significand: u64,
    pub exponent_sign: u16,
    pub reserved: [u8; 6],
}

/// x87 environment retained at lifted-function boundaries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct X87State {
    pub registers: [X87Register; 8],
    pub control: u16,
    pub status: u16,
    pub tag: u16,
    pub opcode: u16,
    pub instruction_pointer: u64,
    pub data_pointer: u64,
    pub mmx_active: u32,
    pub reserved: u32,
}

impl Default for X87State {
    fn default() -> Self {
        Self {
            registers: [X87Register::default(); 8],
            control: 0x037f,
            status: 0,
            tag: 0xffff,
            opcode: 0,
            instruction_pointer: 0,
            data_pointer: 0,
            mmx_active: 0,
            reserved: 0,
        }
    }
}
