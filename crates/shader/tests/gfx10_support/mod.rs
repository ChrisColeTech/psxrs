#![allow(dead_code)]

pub mod barrier_program;
pub mod bcnt_program;
pub mod compare;
pub mod elect_program;
pub mod evaluator;
pub mod fetch;
pub mod first_lane_program;
pub mod group_effects;
pub mod group_ir;
pub mod guarded_program;
pub mod guest_program;
pub mod half_cases;
pub mod interpreter;
pub mod lane_masks;
pub mod lane_program;
pub mod lane_shapes;
pub mod lane_values;
pub mod lane_zero_program;
pub mod lengths;
pub mod llvm;
pub mod loaded_format_program;
pub mod loaded_program;
pub mod loaded_values;
pub mod loop_bcnt_program;
pub mod loop_exits_program;
pub mod mbcnt_program;
pub mod more_cases;
mod operands;
pub mod operations;
pub mod or_program;
pub mod packed_cases;
pub mod part_program;
pub mod pixel;
pub mod range_program;
pub mod raw_program;
pub mod read_address;
pub mod readlane_program;
pub mod scalar_cases;
pub mod scan;
pub mod sdwa_cases;
pub mod shared_program;
pub mod store_reference;
pub mod swap_program;
pub mod text;
pub mod thread_ir;
pub mod thread_program;
pub mod title;
pub mod user_words;
pub mod vccz_program;
pub mod vertex;
pub mod wave;
pub mod wide_cases;
pub mod world;

/// A denormal float as a zero of its sign.
pub fn flushed(word: u32) -> u32 {
    interpreter::flushed(word)
}

/// The bits of a float, rounded toward zero to a 16-bit float's.
pub fn half_toward_zero(word: u32) -> u32 {
    interpreter::half_toward_zero(f32::from_bits(word))
}

/// The value of the 16-bit float in the low half of `bits`.
pub fn half_to_float(bits: u32) -> f32 {
    interpreter::half_to_float(bits)
}

/// Whether two words hold the same 16-bit floats, where any NaN is as good as another.
pub fn same_halves(left: u32, right: u32) -> bool {
    let half = |word: u32, shift: u32| half_to_float(word >> shift & 0xffff);
    let same = |shift| world::same(half(left, shift).to_bits(), half(right, shift).to_bits());
    same(0) && same(16)
}
