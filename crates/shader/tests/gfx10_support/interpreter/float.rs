//! Float operations as the ISA text defines them, on their bits. The results AMD does not
//! define exactly are computed in 64 bits and rounded.

use std::f64::consts::TAU;

/// The 16-bit float nearest to `value` on the side of zero, as its bits.
pub fn half_toward_zero(value: f32) -> u32 {
    let sign = value.to_bits() >> 16 & 0x8000;
    let magnitude = value.abs();
    let bits = magnitude.to_bits();
    sign | if value.is_nan() {
        0x7e00
    } else if value.is_infinite() {
        0x7c00
    } else if magnitude >= 65504.0 {
        0x7bff
    } else if magnitude < 2.0_f32.powi(-14) {
        (magnitude * 2.0_f32.powi(24)) as u32
    } else {
        ((bits >> 23) - 112) << 10 | bits >> 13 & 0x3ff
    }
}

/// The 16-bit float nearest to `value`, ties to even, as its bits; finite values below the
/// largest 16-bit float only.
pub fn half_nearest(value: f32) -> u32 {
    let bits = value.to_bits();
    let (sign, magnitude) = (bits >> 16 & 0x8000, value.abs());
    assert!(magnitude < 65504.0, "{value}");
    if magnitude < 2.0_f32.powi(-14) {
        return sign | (magnitude * 2.0_f32.powi(24)).round_ties_even() as u32;
    }
    let (kept, dropped) = (bits >> 13 & 0x3ff, bits & 0x1fff);
    let mut half = ((bits >> 23 & 0xff) - 112) << 10 | kept;
    if dropped > 0x1000 || (dropped == 0x1000 && kept & 1 == 1) {
        half += 1;
    }
    sign | half
}

/// The value of the 16-bit float in the low half of `bits`.
pub fn half_to_float(bits: u32) -> f32 {
    let (exponent, fraction) = ((bits >> 10 & 31) as i32, (bits & 0x3ff) as f32);
    let magnitude = match exponent {
        0 => fraction * 2.0_f32.powi(-24),
        31 if fraction == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1024.0 + fraction) * 2.0_f32.powi(exponent - 25),
    };
    if bits & 0x8000 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

/// A float scaled to a normalized 16-bit integer and rounded to nearest even.
pub fn normalized(value: f32, signed: bool) -> u32 {
    let (least, most) = if signed {
        (-1.0, 32767.0)
    } else {
        (0.0, 65535.0)
    };
    if value.is_nan() {
        return 0;
    }
    let scaled = f64::from(value).clamp(least, 1.0) * most;
    scaled.round_ties_even() as i32 as u32 & 0xffff
}

/// The middle of three, or the smallest number if any is not one.
pub fn median(values: [f32; 3]) -> f32 {
    if values.iter().any(|value| value.is_nan()) {
        return values.into_iter().fold(f32::NAN, f32::min);
    }
    let mut sorted = values;
    sorted.sort_by(f32::total_cmp);
    sorted[1]
}

/// Sine or cosine of an angle in turns.
pub fn circle(turns: f32, function: fn(f64) -> f64) -> f32 {
    let turns = f64::from(turns);
    function((turns - turns.round_ties_even()) * TAU) as f32
}

pub fn unary(name: &str, value: f32) -> Option<f32> {
    let wide = f64::from(value);
    Some(match name {
        "v_rcp_f32" | "v_rcp_iflag_f32" => (1.0 / wide) as f32,
        "v_rsq_f32" => (1.0 / wide.sqrt()) as f32,
        "v_sqrt_f32" => value.sqrt(),
        "v_exp_f32" => wide.exp2() as f32,
        "v_log_f32" => wide.log2() as f32,
        "v_sin_f32" => circle(value, f64::sin),
        "v_cos_f32" => circle(value, f64::cos),
        "v_trunc_f32" => value.trunc(),
        "v_ceil_f32" => value.ceil(),
        "v_floor_f32" => value.floor(),
        "v_rndne_f32" => value.round_ties_even(),
        "v_fract_f32" => {
            let fraction = value - value.floor();
            if fraction >= 1.0 {
                f32::from_bits(0x3f7f_ffff)
            } else {
                fraction
            }
        }
        _ => return None,
    })
}

/// A denormal as a zero of its sign.
pub fn flushed(word: u32) -> u32 {
    if f32::from_bits(word).is_subnormal() {
        word & 0x8000_0000
    } else {
        word
    }
}

/// Two- and three-source float operations. `c` is the destination for `v_mac` and `v_fmac`.
/// With `flush`, so is the product that the unfused ones round.
pub fn combine(name: &str, [a, b, c]: [f32; 3], flush: bool) -> Option<f32> {
    let product = match flush {
        true => f32::from_bits(flushed((a * b).to_bits())),
        false => a * b,
    };
    Some(match name {
        "v_add_f32" => a + b,
        "v_sub_f32" => a - b,
        "v_mul_f32" => a * b,
        "v_min_f32" => a.min(b),
        "v_max_f32" => a.max(b),
        "v_mad_f32" | "v_mac_f32" | "v_madmk_f32" | "v_madak_f32" => product + c,
        "v_fma_f32" | "v_fmac_f32" | "v_fmaak_f32" => a.mul_add(b, c),
        "v_med3_f32" => median([a, b, c]),
        "v_min3_f32" => a.min(b).min(c),
        "v_max3_f32" => a.max(b).max(c),
        // DX9's rule: a zero times anything, even infinity or NaN, is +0.
        "v_mul_legacy_f32" | "v_mad_legacy_f32" => {
            let product = if a == 0.0 || b == 0.0 { 0.0 } else { product };
            if name == "v_mad_legacy_f32" {
                product + c
            } else {
                product
            }
        }
        _ => return None,
    })
}
