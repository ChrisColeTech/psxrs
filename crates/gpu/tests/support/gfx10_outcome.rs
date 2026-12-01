//! What the console gives for one input of an operation, and whether what a device drew is
//! that. The test that uses this also declares `gfx10_support`.

use crate::gfx10_support::compare::Program;
use crate::gfx10_support::flushed;
use crate::gfx10_support::world::{World, same};

pub struct Outcome {
    pub input: [u32; 3],
    /// The console's result. It flushes 32-bit denormals.
    pub console: u32,
    /// The results where some of the denormal inputs are flushed and no result is, and a
    /// zero where the console's is the smallest normal float. It keeps a product that only
    /// rounds up to that one, and a device may flush it.
    pub otherwise: Vec<u32>,
    pub drawn: u32,
}

impl Outcome {
    /// `program` takes the input from user data.
    pub fn new(program: &Program, input: [u32; 3], drawn: u32) -> Self {
        let result = |input: [u32; 3], flush: bool| {
            let mut world = World::new(0, 3);
            world.user_data = input.to_vec();
            program.interpreted(&world, flush)[0]
        };
        let console = result(input, true);
        let some_flushed = |choice: u32| {
            let pick = |index: usize| match choice >> index & 1 {
                0 => input[index],
                _ => flushed(input[index]),
            };
            result([pick(0), pick(1), pick(2)], false)
        };
        let mut otherwise: Vec<u32> = (0..8).map(some_flushed).collect();
        if console & 0x7fff_ffff == f32::MIN_POSITIVE.to_bits() {
            otherwise.push(console & 0x8000_0000);
        }
        Self {
            input,
            console,
            otherwise,
            drawn,
        }
    }
}

/// How far from the exact result Vulkan lets an inexact operation be: relative, then
/// absolute. An exponential's depends on its input, which is at most 128 for a finite result.
fn tolerance(name: &str) -> (f32, f32) {
    let ulp = f32::EPSILON;
    match name {
        "v_sin_f32" | "v_cos_f32" => (0.0, 1.0 / 2048.0),
        "v_exp_f32" => (ulp * (3.0 + 2.0 * 128.0), 0.0),
        "v_log_f32" => (ulp * 3.0, 1.0 / 2_097_152.0),
        // Both are 1 / x, a division, which Vulkan's "Precision of core SPIR-V Instructions"
        // allows 2.5 ULP. A shader test checks that their modules are the same.
        "v_rcp_f32" | "v_rcp_iflag_f32" => (ulp * 2.5, 0.0),
        "v_rsq_f32" => (ulp * 2.0, 0.0),
        // Defined as 1 / inversesqrt(x).
        "v_sqrt_f32" => (ulp * 4.5, 0.0),
        _ => panic!("{name} is exact"),
    }
}

/// Whether the result drawn for the operation `name` is the one expected, or near enough for
/// an inexact one.
pub fn agrees(name: &str, inexact: bool, expected: u32, drawn: u32) -> bool {
    if same(expected, drawn) || !inexact {
        return same(expected, drawn);
    }
    let (relative, absolute) = tolerance(name);
    let (expected, drawn) = (f32::from_bits(expected), f32::from_bits(drawn));
    (expected - drawn).abs() <= (expected.abs() * relative).max(absolute)
}
