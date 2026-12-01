//! gfx7 operations with the results that the Sea Islands ISA text gives them.

use crate::gfx10_support::operations::EDGES;

/// An operation on v0 to v2 that leaves its result in v3, and the ISA's result.
type Case = (&'static str, &'static [u32], fn([f32; 3]) -> f32);

/// The middle of three, or the smallest number when any is NaN.
fn median(values: [f32; 3]) -> f32 {
    if values.iter().any(|value| value.is_nan()) {
        return values.into_iter().fold(f32::NAN, f32::min);
    }
    let mut sorted = values;
    sorted.sort_by(f32::total_cmp);
    sorted[1]
}

/// v3 = vcc ? v2 : v1.
const PICK: u32 = 0x0006_0501;

fn pick(condition: bool, [_, b, c]: [f32; 3]) -> f32 {
    if condition { c } else { b }
}

/// v3 = v0 - floor(v0), then 0x3f7fffff when that is at least as large: what a program that
/// limits a fraction itself would do.
const LIMITED: [u32; 6] = [
    0x7e06_4900, // v_floor_f32 v3, v0
    0x0806_0700, // v_sub_f32 v3, v0, v3
    0x7e08_02ff, // v_mov_b32 v4, 0x3f7fffff
    0x3f7f_ffff,
    0x7c0c_0903, // v_cmp_ge_f32 vcc, v3, v4
    0x0006_0903, // v_cndmask_b32 v3, v3, v4, vcc
];

fn limited([a, ..]: [f32; 3]) -> f32 {
    let (fraction, limit) = (a - a.floor(), f32::from_bits(0x3f7f_ffff));
    if fraction >= limit { limit } else { fraction }
}

pub const FRACT: &[u32] = &[0x7e06_4100];

pub const CASES: [Case; 13] = [
    ("a limited fraction", &LIMITED, limited),
    ("v_cmp_nge_f32", &[0x7c12_0300, PICK], |v| {
        pick(v[0].partial_cmp(&v[1]).is_none_or(|order| order.is_lt()), v)
    }),
    ("v_cmp_nlt_f32", &[0x7c1c_0300, PICK], |v| {
        pick(v[0].partial_cmp(&v[1]).is_none_or(|order| order.is_ge()), v)
    }),
    ("v_cmp_u_f32", &[0x7c10_0300, PICK], |v| {
        pick(v[0].is_nan() || v[1].is_nan(), v)
    }),
    ("v_cmp_o_f32", &[0x7c0e_0300, PICK], |v| {
        pick(!v[0].is_nan() && !v[1].is_nan(), v)
    }),
    ("v_cmp_neq_f32 v0, v0", &[0x7c1a_0100, PICK], |v| {
        pick(v[0].is_nan(), v)
    }),
    ("v_fract_f32", FRACT, |[a, ..]| a - a.floor()),
    ("v_med3_f32", &[0xd2ae_0003, 0x040a_0300], median),
    ("v_mul_f32 0, v0", &[0x1006_0080], |[a, ..]| 0.0 * a),
    ("v_sub_f32 v0, v0", &[0x0806_0100], |[a, ..]| {
        if a.is_finite() { 0.0 } else { f32::NAN }
    }),
    ("v_add_f32 0, v0", &[0x0606_0080], |[a, ..]| 0.0 + a),
    ("v_add_f32", &[0x0606_0300], |[a, b, _]| a + b),
    ("v_mul_f32", &[0x1006_0300], |[a, b, _]| a * b),
];

/// Whether the text (or the float mode, which is not an input) leaves this result open. It
/// does not say that a fraction stays below 1.0, and a product that only rounds up to the
/// smallest normal float may be flushed first.
pub fn open(name: &str, result: f32) -> bool {
    result.is_subnormal()
        || (name == "v_mul_f32" && result.abs() == f32::MIN_POSITIVE)
        || (name == "v_fract_f32" && result == 1.0)
}

/// The edges that are not denormal, in threes that bring each one to each place and put two
/// and three NaNs together.
pub fn inputs() -> Vec<[f32; 3]> {
    let edges = EDGES.map(f32::from_bits).into_iter();
    let edges: Vec<f32> = edges.filter(|edge| !edge.is_subnormal()).collect();
    let steps = [(0, 0), (1, 2), (5, 11), (7, 3), (13, 13)];
    let at = |index: usize| edges[index % edges.len()];
    let threes = |index: usize| steps.map(|(b, c)| [at(index), at(index + b), at(index + c)]);
    (0..edges.len()).flat_map(threes).collect()
}
