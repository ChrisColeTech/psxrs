//! A formatted store's element, written out from the conversions' definitions in plain
//! arithmetic (`translate/gfx10/formatted_store/pack.rs` states them), and register values that
//! reach their edges.

use shader::gfx10::{BufferFormat, NumberFormat};

/// `x * most` rounded to nearest even, for a float in [0, 1).
fn scaled(x: f32, most: u32) -> u32 {
    (f64::from(x) * f64::from(most)).round_ties_even() as u32
}

/// The field of a normalized component of largest `most` (signed: negated when negative).
fn norm(bits: u32, most: u32, signed: bool) -> u32 {
    let x = f32::from_bits(bits);
    if x.is_nan() || x == 0.0 || (!signed && x < 0.0) {
        return 0;
    }
    let magnitude = if x.abs() >= 1.0 {
        most
    } else {
        scaled(x.abs(), most)
    };
    if x < 0.0 {
        magnitude.wrapping_neg()
    } else {
        magnitude
    }
}

/// A finite non-negative value as a small float of `fraction` fraction bits, rounded toward
/// zero.
fn small_finite(value: f64, fraction: u32) -> u32 {
    let infinity = 31 << fraction;
    if value < 2f64.powi(-14) {
        return (value / 2f64.powi(-14 - fraction.cast_signed())).floor() as u32;
    }
    let mut exponent = value.log2().floor() as i32;
    if 2f64.powi(exponent) > value {
        exponent -= 1;
    }
    if exponent > 15 {
        return infinity - 1;
    }
    let rest = value / 2f64.powi(exponent) - 1.0;
    let field = (rest * f64::from(1u32 << fraction)).floor() as u32;
    ((exponent + 15).cast_unsigned() << fraction) | field
}

/// A small float of `fraction` fraction bits, rounded toward zero.
fn small(bits: u32, fraction: u32, signed: bool) -> u32 {
    let x = f32::from_bits(bits);
    let sign = if signed && bits >> 31 == 1 {
        1 << (5 + fraction)
    } else {
        0
    };
    let infinity = 31 << fraction;
    let magnitude = if x.is_nan() {
        let top = (bits & 0x7f_ffff) >> (23 - fraction);
        infinity | top.max(1)
    } else if !signed && x < 0.0 {
        return 0;
    } else if x.is_infinite() {
        infinity
    } else {
        small_finite(f64::from(x.abs()), fraction)
    };
    sign | magnitude
}

fn field(number: NumberFormat, width: u32, value: u32) -> u32 {
    let mask = u32::MAX >> (32 - width);
    match number {
        _ if width == 32 => value,
        NumberFormat::Uint => value.min(mask),
        NumberFormat::Sint => {
            let most = (mask >> 1).cast_signed();
            (value.cast_signed().clamp(-most - 1, most)).cast_unsigned() & mask
        }
        NumberFormat::Unorm => norm(value, mask, false),
        NumberFormat::Snorm => norm(value, mask >> 1, true) & mask,
        NumberFormat::Float if width == 16 => small(value, 10, true),
        NumberFormat::Float => small(value, width - 5, false),
        other => panic!("no store rule for {other:?}"),
    }
}

/// The element's dwords for a store of `channels` registers holding `data` (one word for an
/// element under a dword).
pub fn expected(format: BufferFormat, channels: usize, data: [u32; 4]) -> Vec<u32> {
    let mut words = vec![0; (format.bytes() / 4).max(1) as usize];
    let registers = data.iter().take(channels).copied();
    let values = registers.chain(std::iter::repeat(0));
    for (component, value) in (0..format.widths.len()).zip(values) {
        let (first, width) = format.component(component).expect("component");
        words[(first / 32) as usize] |= field(format.number, width, value) << (first % 32);
    }
    words
}

const FLOATS: [f32; 16] = [
    0.0,
    -0.0,
    0.5,
    1.0,
    -1.0,
    2.0,
    0.333_333_34,
    -0.75,
    1e-6,
    65504.0,
    70000.0,
    0.999_999_9,
    -1e10,
    6.1e-5,
    3e-8,
    0.501_960_8,
];
/// Infinities, NaNs (one with only a low fraction bit), denormals, and floats near a tie.
const SPECIAL: [u32; 8] = [
    0x7f80_0000,
    0xff80_0000,
    0x7fc0_0000,
    0x7f80_0001,
    0x0000_0001,
    0x8000_0001,
    0x3f00_8081,
    0x3b80_8081,
];
const INTEGERS: [u32; 12] = [
    0,
    1,
    127,
    128,
    255,
    256,
    1023,
    65535,
    70000,
    u32::MAX,
    1 << 31,
    0xffff_ff7f,
];

/// The values each channel gets: rotated by channel, so components differ.
pub fn cases() -> Vec<[u32; 4]> {
    let all: Vec<u32> = FLOATS
        .iter()
        .map(|x| x.to_bits())
        .chain(SPECIAL)
        .chain(INTEGERS)
        .collect();
    (0..all.len())
        .map(|i| std::array::from_fn(|c| all[(i + c * 7) % all.len()]))
        .collect()
}
