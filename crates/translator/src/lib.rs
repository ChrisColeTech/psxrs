//! Strict x86-64 decoder and generated-C integer lifter.

mod c_access;
mod c_arm64_fp;
mod c_convert;
mod c_crypto;
mod c_declared;
mod c_f80;
mod c_f80_convert;
mod c_f80_math;
mod c_f80_mul;
mod c_fma_fast;
mod c_fp_fast;
mod c_header;
mod c_integer_ext;
mod c_items;
mod c_lane_ext;
mod c_memory;
mod c_mxcsr;
mod c_pcmpstr;
mod c_permute;
mod c_remaining;
mod c_runtime;
mod c_simd;
mod c_split;
mod c_tokens;
mod c_unwind;
mod c_vec_access;
mod c_watch;
mod c_x87;
mod c_x87_math;
mod c_x87_soft;
mod c_x87_soft_math;
mod condition;
mod decode;
mod emit;
mod emit_chunks;
mod emit_class;
mod emit_flow;
mod emit_hook;
mod emit_resume;
mod emit_table;
mod emit_trace;
mod error;
mod flag_live;
mod flag_scan;
mod flags;
mod integer;
mod lower;
mod lower_alu;
mod lower_atomic;
mod lower_bits;
mod lower_bmi;
mod lower_bmi2;
mod lower_cache;
mod lower_extra;
mod lower_misc;
mod lower_string;
mod operand;
mod resume;
mod simd;
mod simd_convert;
mod simd_core;
mod simd_crypto;
mod simd_integer;
mod simd_integer_ext;
mod simd_lane;
mod simd_lane_ext;
mod simd_mask;
mod simd_move_ext;
mod simd_operand;
mod simd_permutation_ext;
mod simd_permute;
mod simd_remaining;
mod table_bound;
mod table_path;
mod tables;
mod targets;
mod x87;

pub use c_items::HeaderIndex;
pub use c_runtime::{ABI_VERSION, OUT_OF_LINE, package_header, package_runtime};
pub use c_unwind::emit_unwind;
pub use decode::{
    DecodedFunction, decode_function, decode_function_in_image, decode_instruction_extents,
};
pub use emit::runtime_header;
pub use emit_chunks::{Chunk, EmitOptions, emit_chunks};
pub use emit_hook::Hook;
pub use emit_table::{emit_function_declarations, emit_function_table};
pub use error::TranslateError;
pub use resume::{points_in, resume_owners};
pub use tables::{JumpTable, recognize_jump_tables};
pub use targets::{end_after_call, leaving_targets};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstructionSupport {
    Implemented,
    NamedUnsupported(String),
    Invalid(String),
}

pub fn instruction_support(instruction: &iced_x86::Instruction) -> InstructionSupport {
    match lower::lower(instruction) {
        Ok(lower::Lowered::Unsupported(_, name)) => InstructionSupport::NamedUnsupported(name),
        Ok(_) => InstructionSupport::Implemented,
        Err(error) => InstructionSupport::Invalid(error.to_string()),
    }
}
