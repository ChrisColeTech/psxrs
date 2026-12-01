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
    pub resume_owner: u64,
    pub resume_pc: u64,
    pub frame_generation: u64,
    pub signal_mask: u64,
    pub unwind_status: u32,
    pub control_reserved: u32,
    pub fs_base: u64,
    pub boundary_address: u64,
    pub boundary_callsite: u64,
    pub boundary_hit: u32,
    pub dispatch_kind: u32,
    pub dispatch_source: u64,
    /// Where the last `ret` that also drops bytes found its return address.
    pub return_slot: u64,
    /// The newest pending call that the guest left without returning from it: its slot, its
    /// return address and where it is. Zero when the guest has left none.
    pub left_slot: u64,
    pub left_back: u64,
    pub left_site: u64,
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
            resume_owner: 0,
            resume_pc: 0,
            frame_generation: 0,
            signal_mask: 0,
            unwind_status: 0,
            control_reserved: 0,
            fs_base: 0,
            boundary_address: 0,
            boundary_callsite: 0,
            boundary_hit: 0,
            dispatch_kind: 0,
            dispatch_source: 0,
            return_slot: 0,
            left_slot: 0,
            left_back: 0,
            left_site: 0,
        }
    }
}
