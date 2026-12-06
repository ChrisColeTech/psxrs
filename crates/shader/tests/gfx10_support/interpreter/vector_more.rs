//! More vector operations from the ISA text: integer forms, every compare outcome and the
//! class compare, and the carry forms.

use std::cmp::Ordering::{Equal, Greater, Less};

use super::float::half_to_float;

/// A compare's outcome by the part of its name after `v_cmp_` or `v_cmpx_`.
pub fn compare(name: &str, a: u32, b: u32) -> Option<bool> {
    let (x, y) = (f32::from_bits(a), f32::from_bits(b));
    let (ia, ib) = (a as i32, b as i32);
    let order = x.partial_cmp(&y);
    Some(match name {
        "f_f32" | "f_i32" | "f_u32" => false,
        "tru_f32" | "t_i32" | "t_u32" => true,
        "lt_f32" => x < y,
        "eq_f32" => x == y,
        "le_f32" => x <= y,
        "gt_f32" => x > y,
        // Ordered and unequal: false for NaN. The `n` forms are each one's negation, so they
        // are true for NaN.
        "lg_f32" => matches!(order, Some(Less | Greater)),
        "ge_f32" => x >= y,
        "o_f32" => order.is_some(),
        "u_f32" => order.is_none(),
        "nge_f32" => !matches!(order, Some(Greater | Equal)),
        "nlg_f32" => !matches!(order, Some(Less | Greater)),
        "ngt_f32" => !matches!(order, Some(Greater)),
        "nle_f32" => !matches!(order, Some(Less | Equal)),
        "neq_f32" => order != Some(Equal),
        "nlt_f32" => !matches!(order, Some(Less)),
        "lt_i32" => ia < ib,
        "eq_i32" => ia == ib,
        "le_i32" => ia <= ib,
        "gt_i32" => ia > ib,
        "ne_i32" => ia != ib,
        "ge_i32" => ia >= ib,
        "lt_u32" => a < b,
        "eq_u32" => a == b,
        "le_u32" => a <= b,
        "gt_u32" => a > b,
        "ne_u32" => a != b,
        "ge_u32" => a >= b,
        "class_f32" => b >> class(x) & 1 != 0,
        _ => return None,
    })
}

/// The class bit of a float: NaNs 0 and 1, then negative infinity to positive infinity.
fn class(x: f32) -> u32 {
    if x.is_nan() {
        return u32::from(x.to_bits() >> 22 & 1 != 0);
    }
    let positive = if x.is_infinite() {
        9
    } else if x == 0.0 {
        6
    } else if x.is_subnormal() {
        7
    } else {
        8
    };
    if x.is_sign_negative() {
        11 - positive
    } else {
        positive
    }
}

fn signed24(word: u32) -> i64 {
    i64::from((word << 8) as i32 >> 8)
}

pub fn integer(name: &str, [a, b, c]: [u32; 3]) -> Option<u32> {
    let (ia, ib, ic) = (a as i32, b as i32, c as i32);
    let joined = u64::from(a) << 32 | u64::from(b);
    let first_set = |word: u32| {
        if word == 0 {
            u32::MAX
        } else {
            word.leading_zeros()
        }
    };
    Some(match name {
        "v_cvt_f32_ubyte0" => f32::from((a & 0xff) as u8).to_bits(),
        "v_cvt_f32_ubyte1" => f32::from((a >> 8 & 0xff) as u8).to_bits(),
        "v_cvt_f32_ubyte2" => f32::from((a >> 16 & 0xff) as u8).to_bits(),
        "v_cvt_f32_ubyte3" => f32::from((a >> 24) as u8).to_bits(),
        "v_cvt_off_f32_i4" => (f32::from(((a << 28) as i32 >> 28) as i8) / 16.0).to_bits(),
        "v_cvt_f32_f16" => half_to_float(a).to_bits(),
        "v_not_b32" => !a,
        "v_bfrev_b32" => a.reverse_bits(),
        "v_ffbl_b32" => {
            if a == 0 {
                u32::MAX
            } else {
                a.trailing_zeros()
            }
        }
        "v_ffbh_u32" => first_set(a),
        "v_ffbh_i32" => first_set(a ^ (ia >> 31) as u32),
        "v_mul_i32_i24" => (signed24(a) * signed24(b)) as u32,
        "v_mul_u32_u24" => (a & 0xff_ffff).wrapping_mul(b & 0xff_ffff),
        "v_mad_i32_i24" => (signed24(a) * signed24(b) + i64::from(ic)) as u32,
        "v_mad_u32_u24" => (a & 0xff_ffff).wrapping_mul(b & 0xff_ffff).wrapping_add(c),
        "v_min_i32" => ia.min(ib) as u32,
        "v_max_i32" => ia.max(ib) as u32,
        "v_min_u32" => a.min(b),
        "v_max_u32" => a.max(b),
        "v_min3_i32" => ia.min(ib).min(ic) as u32,
        "v_max3_i32" => ia.max(ib).max(ic) as u32,
        "v_min3_u32" => a.min(b).min(c),
        "v_max3_u32" => a.max(b).max(c),
        "v_med3_i32" => ia.min(ib).max(ia.max(ib).min(ic)) as u32,
        "v_med3_u32" => a.min(b).max(a.max(b).min(c)),
        "v_bfe_i32" => match c & 31 {
            0 => 0,
            width => ((ia >> (b & 31)) << (32 - width) >> (32 - width)) as u32,
        },
        "v_alignbit_b32" => (joined >> (c & 31)) as u32,
        "v_alignbyte_b32" => (joined >> (8 * (c & 3))) as u32,
        "v_bfm_b32" => (((1_u64 << (a & 31)) - 1) as u32) << (b & 31),
        "v_bcnt_u32_b32" => a.count_ones().wrapping_add(b),
        // Nearest, ties to even, held to 0..=255; NaN 0 (the `as` cast).
        "v_cvt_pk_u8_f32" => {
            let byte = f32::from_bits(a).round_ties_even().clamp(0.0, 255.0) as u32;
            let shift = 8 * (b & 3);
            c & !(0xff << shift) | byte << shift
        }
        _ => return None,
    })
}

/// A carry form: the result and the carry or borrow out, from the sources and the carry in.
pub fn carried(name: &str, [a, b]: [u32; 2], incoming: u64) -> Option<(u32, bool)> {
    let (a, b) = (i64::from(a), i64::from(b));
    let wide = match name {
        "v_add_co_ci_u32" | "v_add_co_u32" => a + b + incoming as i64,
        "v_sub_co_u32" => a - b,
        "v_subrev_co_u32" => b - a,
        "v_subrev_co_ci_u32" => b - a - incoming as i64,
        _ => return None,
    };
    Some((wide as u32, !(0..=i64::from(u32::MAX)).contains(&wide)))
}
