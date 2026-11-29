/// Stable index order used by iced-x86 lowering and generated C.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Gpr {
    Rax,
    Rcx,
    Rdx,
    Rbx,
    Rsp,
    Rbp,
    Rsi,
    Rdi,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
}

/// ABI shared verbatim with generated C. Guest addresses are offsets into `memory_base`.
#[derive(Clone, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Cpu {
    pub gpr: [u64; 16],
    pub rip: u64,
    pub rflags: u64,
    pub memory_base: u64,
    pub memory_size: u64,
    pub stack_base: u64,
    pub stack_size: u64,
    pub unsupported_address: u64,
    pub unsupported_class: u32,
    pub halted: u32,
    pub ymm: [crate::Ymm; 16],
    pub mxcsr: u32,
    pub vector_reserved: u32,
    pub x87: crate::X87State,
}

impl Default for Cpu {
    fn default() -> Self {
        Self {
            gpr: [0; 16],
            rip: 0,
            rflags: 2,
            memory_base: 0,
            memory_size: 0,
            stack_base: 0,
            stack_size: 0,
            unsupported_address: 0,
            unsupported_class: 0,
            halted: 0,
            ymm: [crate::Ymm::default(); 16],
            mxcsr: crate::MXCSR_RESET,
            vector_reserved: 0,
            x87: crate::X87State::default(),
        }
    }
}
