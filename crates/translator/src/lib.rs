//! Strict x86-64 decoder and generated-C integer lifter.

mod c_header;
mod c_simd;
mod condition;
mod decode;
mod emit;
mod emit_flow;
mod error;
mod flags;
mod integer;
mod lower;
mod lower_alu;
mod operand;
mod simd;
mod simd_integer;
mod simd_operand;
mod tables;

pub use decode::{DecodedFunction, decode_function, decode_function_in_image};
pub use emit::{Chunk, EmitOptions, emit_chunks, emit_function_table, runtime_header};
pub use error::TranslateError;
pub use tables::{JumpTable, recognize_jump_tables};
