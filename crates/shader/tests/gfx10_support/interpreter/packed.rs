//! VOP3P from the ISA text: packed 16-bit halves and the mixed multiply-adds. A 16-bit
//! result is the exact value rounded once to nearest even (rps5e's measured mix rows), which
//! this computes from a 64-bit sum and its exact error; a mixed 16-bit result keeps the other
//! half of the register (gfx10 never clears it).

use shader::gfx10::{Control, Instruction};

use super::Machine;
use super::float::{flushed, half_to_float};

/// `op_sel`, `op_sel_hi`, `neg_lo`, `neg_hi`, clamp.
type Fields = (u8, u8, u8, u8, bool);

fn bit(field: u8, index: usize) -> bool {
    field >> index & 1 != 0
}

/// x + y, and what rounding it lost, exactly.
pub(super) fn two_sum(x: f64, y: f64) -> (f64, f64) {
    let sum = x + y;
    let y_part = sum - x;
    (sum, (x - (sum - y_part)) + (y - y_part))
}

/// The bits of a 16-bit float whose value is exactly `value` (at most 65504).
fn half_bits(value: f64) -> u32 {
    if value < 2.0_f64.powi(-14) {
        return (value * 2.0_f64.powi(24)) as u32;
    }
    let bits = (value as f32).to_bits();
    ((bits >> 23) - 112) << 10 | bits >> 13 & 0x3ff
}

/// `sum + error`, rounded once to a 16-bit float, ties to even.
pub(super) fn half_of(sum: f64, error: f64) -> u32 {
    if sum.is_nan() {
        return 0x7e00;
    }
    let sign = if sum.is_sign_negative() { 0x8000 } else { 0 };
    let (magnitude, error) = (sum.abs(), if sum < 0.0 { -error } else { error });
    if magnitude.is_infinite() {
        return sign | 0x7c00;
    }
    let exponent = ((magnitude.to_bits() >> 52) as i32 - 1023).max(-14);
    let step = 2.0_f64.powi(exponent - 10);
    let steps = magnitude / step;
    let floor = steps.floor();
    let fraction = steps - floor;
    let odd = floor % 2.0 == 1.0;
    let up = fraction > 0.5 || (fraction == 0.5 && (error > 0.0 || (error == 0.0 && odd)));
    let value = (if up { floor + 1.0 } else { floor }) * step;
    match value >= 65536.0 {
        true => sign | 0x7c00,
        false => sign | half_bits(value),
    }
}

/// The clamp to 0..=1 of an exact value; NaN gives 0.
pub(super) fn clamped((sum, error): (f64, f64), clamp: bool) -> (f64, f64) {
    if !clamp {
        return (sum, error);
    }
    if sum.is_nan() || sum < 0.0 || (sum == 0.0 && error < 0.0) {
        return (0.0, 0.0);
    }
    if sum > 1.0 || (sum == 1.0 && error > 0.0) {
        return (1.0, 0.0);
    }
    (sum, error)
}

impl Machine<'_> {
    pub(super) fn packed(&mut self, instruction: &Instruction) {
        let Control::Packed {
            op_sel,
            op_sel_hi,
            neg_lo,
            neg_hi,
            clamp,
        } = instruction.control
        else {
            panic!("{instruction:?}");
        };
        let fields = (op_sel, op_sel_hi, neg_lo, neg_hi, clamp);
        let words: Vec<u32> = instruction.sources.iter().map(|s| self.word(s)).collect();
        let destination = instruction.destination.expect("a destination");
        let old = self.vector[match destination.register {
            shader::gfx10::Register::Vgpr(number) => usize::from(number),
            other => panic!("{other:?}"),
        }];
        let name = instruction.mnemonic();
        let value = match name {
            "v_fma_mix_f32" | "v_fma_mixlo_f16" | "v_fma_mixhi_f16" => {
                self.mixed(name, &words, fields, old)
            }
            _ => {
                let lane = |high: bool| packed_lane(name, &words, fields, high);
                lane(false) | lane(true) << 16
            }
        };
        self.set_vector(&destination, 0, value);
    }

    fn mixed(&self, name: &str, words: &[u32], fields: Fields, old: u32) -> u32 {
        let (op_sel, op_sel_hi, neg_lo, neg_hi, clamp) = fields;
        let source = |index: usize| {
            let word = words[index];
            let mut value = match bit(op_sel_hi, index) {
                true => half_to_float(word >> (16 * u32::from(bit(op_sel, index)))),
                false if self.flush => f32::from_bits(flushed(word)),
                false => f32::from_bits(word),
            };
            if bit(neg_hi, index) {
                value = value.abs();
            }
            if bit(neg_lo, index) {
                value = -value;
            }
            value
        };
        let [a, b, c] = [source(0), source(1), source(2)];
        if name == "v_fma_mix_f32" {
            let mut value = a.mul_add(b, c);
            if self.flush {
                value = f32::from_bits(flushed(value.to_bits()));
            }
            if clamp {
                value = if value > 0.0 { value.min(1.0) } else { 0.0 };
            }
            return value.to_bits();
        }
        let exact = two_sum(f64::from(a) * f64::from(b), f64::from(c));
        let (sum, error) = clamped(exact, clamp);
        let half = half_of(sum, error);
        match name {
            "v_fma_mixlo_f16" => old & 0xffff_0000 | half,
            _ => old & 0xffff | half << 16,
        }
    }
}

/// One half of a packed result.
fn packed_lane(name: &str, words: &[u32], fields: Fields, high: bool) -> u32 {
    let (op_sel, op_sel_hi, neg_lo, neg_hi, clamp) = fields;
    let (select, negate) = if high {
        (op_sel_hi, neg_hi)
    } else {
        (op_sel, neg_lo)
    };
    let half = |index: usize| {
        let bits = words[index] >> (16 * u32::from(bit(select, index))) & 0xffff;
        if bit(negate, index) {
            bits ^ 0x8000
        } else {
            bits
        }
    };
    let float = |index: usize| f64::from(half_to_float(half(index)));
    let exact = match name {
        "v_pk_add_i16" => return half(0).wrapping_add(half(1)) & 0xffff,
        "v_pk_sub_i16" => return half(0).wrapping_sub(half(1)) & 0xffff,
        "v_pk_lshlrev_b16" => return half(1) << (half(0) & 15) & 0xffff,
        "v_pk_add_f16" => two_sum(float(0), float(1)),
        "v_pk_mul_f16" => (float(0) * float(1), 0.0),
        "v_pk_min_f16" => (float(0).min(float(1)), 0.0),
        "v_pk_max_f16" => (float(0).max(float(1)), 0.0),
        "v_pk_fma_f16" => two_sum(float(0) * float(1), float(2)),
        other => panic!("{other}"),
    };
    let (sum, error) = clamped(exact, clamp);
    half_of(sum, error)
}
