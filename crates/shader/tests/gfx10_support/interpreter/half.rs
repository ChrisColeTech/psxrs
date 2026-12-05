//! 16-bit float operations from the ISA text. A source is a half of its register (`op_sel`,
//! or the SDWA select); `abs` and `neg` act on that 16-bit float's sign. A 16-bit result is
//! the exact value rounded once; outside SDWA it goes to the half `op_sel` bit 3 names and the
//! other half is kept (gfx10 keeps it), in SDWA form it is extended with zeros and placed.

use shader::gfx10::{Control, Instruction, Register};

use super::float::{circle, flushed, half_to_float, median};
use super::packed::{clamped, half_of, two_sum};
use super::vector::{placed, result, selected};
use super::vector_more::compare;
use super::{EXEC, Machine};

/// Whether this file has the operation.
pub fn is_half(name: &str) -> bool {
    name.ends_with("_f16") || name == "v_cvt_f16_f32" || name == "v_pack_b32_f16"
}

impl Machine<'_> {
    pub(super) fn half(&mut self, instruction: &Instruction) {
        let name = instruction.mnemonic();
        let (sdwa, halves) = match instruction.control {
            Control::Sdwa(_) => (true, 0),
            Control::Output { halves, .. } => (false, halves),
            _ => (false, 0),
        };
        let bits = |index: usize| {
            let source = &instruction.sources[index];
            let word = selected(instruction, index, self.word(source));
            let word = if sdwa {
                word
            } else {
                word >> (16 * u32::from(halves >> index & 1))
            };
            let mut bits = word & 0xffff;
            if source.absolute {
                bits &= 0x7fff;
            }
            if source.negate {
                bits ^= 0x8000;
            }
            bits
        };
        let float = |index: usize| f64::from(half_to_float(bits(index)));
        if let Some(outcome) = name.strip_prefix("v_cmpx_").or(name.strip_prefix("v_cmp_")) {
            let outcome = outcome.replace("_f16", "_f32");
            let [a, b] = [0, 1].map(|index| (float(index) as f32).to_bits());
            let holds = self.on() && compare(&outcome, a, b).expect("an f16 compare");
            let mask = match name.starts_with("v_cmpx_") {
                true => EXEC,
                false => Self::number(instruction.destination.expect("a mask").register),
            };
            return self.set_mask(mask, u64::from(holds));
        }
        let destination = instruction.destination.expect("a destination");
        let old = match destination.register {
            Register::Vgpr(number) => self.vector[usize::from(number)],
            other => panic!("{other:?}"),
        };
        let exact = match name {
            "v_cvt_f32_f16" => {
                let value = result(instruction, half_to_float(bits(0)).to_bits());
                return self.set_vector(&destination, 0, placed(instruction, old, value));
            }
            "v_pack_b32_f16" => return self.set_vector(&destination, 0, bits(0) | bits(1) << 16),
            "v_cvt_f16_f32" => {
                let source = &instruction.sources[0];
                let mut word = selected(instruction, 0, self.word(source));
                if source.absolute {
                    word &= 0x7fff_ffff;
                }
                if source.negate {
                    word ^= 0x8000_0000;
                }
                let word = if self.flush { flushed(word) } else { word };
                (f64::from(f32::from_bits(word)), 0.0)
            }
            // Not exactly defined: the exact value, rounded once.
            "v_rcp_f16" => (1.0 / float(0), 0.0),
            "v_sqrt_f16" => (float(0).sqrt(), 0.0),
            "v_rsq_f16" => (1.0 / float(0).sqrt(), 0.0),
            "v_log_f16" => (float(0).log2(), 0.0),
            "v_exp_f16" => (float(0).exp2(), 0.0),
            "v_sin_f16" => (f64::from(circle(float(0) as f32, f64::sin)), 0.0),
            "v_cos_f16" => (f64::from(circle(float(0) as f32, f64::cos)), 0.0),
            "v_add_f16" => two_sum(float(0), float(1)),
            "v_sub_f16" => two_sum(float(0), -float(1)),
            "v_subrev_f16" => two_sum(float(1), -float(0)),
            "v_mul_f16" => (float(0) * float(1), 0.0),
            "v_max_f16" => (float(0).max(float(1)), 0.0),
            "v_min_f16" => (float(0).min(float(1)), 0.0),
            "v_fma_f16" => two_sum(float(0) * float(1), float(2)),
            "v_max3_f16" => (float(0).max(float(1)).max(float(2)), 0.0),
            "v_min3_f16" => (float(0).min(float(1)).min(float(2)), 0.0),
            "v_med3_f16" => {
                let values = [0, 1, 2].map(|index| float(index) as f32);
                (f64::from(median(values)), 0.0)
            }
            other => panic!("{other}"),
        };
        let clamp = match instruction.control {
            Control::Output { clamp, .. } => clamp,
            Control::Sdwa(control) => control.clamp,
            _ => false,
        };
        let (sum, error) = clamped(exact, clamp);
        let half = half_of(sum, error);
        let value = match (sdwa, halves >> 3 & 1 != 0) {
            (true, _) => placed(instruction, old, half),
            (false, true) => old & 0xffff | half << 16,
            (false, false) => old & 0xffff_0000 | half,
        };
        self.set_vector(&destination, 0, value);
    }
}
