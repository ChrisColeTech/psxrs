//! `v_movrels_b32` and `v_movreld_b32`: a move from VGPR source + M0, and a move to VGPR
//! destination + M0 (RDNA ISA, "VGPR indexing").

use shader::gfx10::{Instruction, Register};

use super::float::flushed;
use super::vector::{placed, result};
use super::{M0, Machine};

impl Machine<'_> {
    /// `v_ldexp_f32` (the source times two to the power of the exponent, rounded once from the
    /// exact product) and `v_cvt_rpi_i32_f32` (the floor of the exact sum with one half, a NaN
    /// as `v_cvt_flr_i32_f32` has it).
    fn scaled(&mut self, instruction: &Instruction, name: &str, words: [u32; 3]) -> bool {
        let source = if self.flush {
            flushed(words[0])
        } else {
            words[0]
        };
        let x = f32::from_bits(source);
        let bits = match name {
            "v_ldexp_f32" => {
                let exponent = (words[1] as i32).clamp(-1000, 1000);
                let product = (f64::from(x) * 2f64.powi(exponent)) as f32;
                let bits = product.to_bits();
                if self.flush { flushed(bits) } else { bits }
            }
            "v_cvt_rpi_i32_f32" if x.is_nan() => 0x7fff_ffff + (source >> 31),
            "v_cvt_rpi_i32_f32" => (f64::from(x) + 0.5).floor() as i32 as u32,
            _ => return false,
        };
        let destination = instruction.destination.expect("a destination");
        let Register::Vgpr(number) = destination.register else {
            panic!("{destination:?}");
        };
        let old = self.vector[usize::from(number)];
        self.set_vector(
            &destination,
            0,
            placed(instruction, old, result(instruction, bits)),
        );
        true
    }

    /// `v_cmp_*_u64`, `_i64` and their `v_cmpx_*`: the lane's two 64-bit sources compared as
    /// the ISA text has it, into the mask (EXEC for `v_cmpx_*`) when the lane is on.
    fn wide_compare(&mut self, instruction: &Instruction, name: &str) -> bool {
        let (exec, rest) = match (name.strip_prefix("v_cmpx_"), name.strip_prefix("v_cmp_")) {
            (Some(rest), _) => (true, rest),
            (_, Some(rest)) => (false, rest),
            _ => return false,
        };
        let Some((outcome, kind)) = rest.split_once('_') else {
            return false;
        };
        if kind != "u64" && kind != "i64" {
            return false;
        }
        let pair = |this: &Self, index: usize| match instruction.sources[index].register {
            Register::Vgpr(n) => {
                let n = usize::from(n);
                u64::from(this.vector[n + 1]) << 32 | u64::from(this.vector[n])
            }
            _ => this.long(&instruction.sources[index]),
        };
        let (a, b) = (pair(self, 0), pair(self, 1));
        let order = match kind {
            "u64" => a.cmp(&b),
            _ => (a as i64).cmp(&(b as i64)),
        };
        let holds = self.on()
            && match outcome {
                "lt" => order.is_lt(),
                "eq" => order.is_eq(),
                "le" => order.is_le(),
                "gt" => order.is_gt(),
                "ne" => order.is_ne(),
                "ge" => order.is_ge(),
                other => panic!("{other}"),
            };
        let target = match exec {
            true => super::EXEC,
            false => Self::number(instruction.destination.expect("a destination").register),
        };
        self.set_mask(target, u64::from(holds));
        true
    }

    /// For `v_movrels_b32`, puts the register it names in `words[0]` and answers the plain
    /// move that writes it; any other operation is left as it is. Past the register file
    /// reads 0, as the translation does. `v_movreld_b32` is done here, and answers "": it
    /// writes the lane's source to the register its destination names plus M0 when the lane
    /// is on, and nothing past the register file.
    pub(super) fn relative(
        &mut self,
        instruction: &Instruction,
        name: &'static str,
        words: &mut [u32; 3],
    ) -> &'static str {
        if self.wide_compare(instruction, name) || self.int16(instruction, name) {
            return "";
        }
        if self.scaled(instruction, name, *words) {
            return "";
        }
        if name == "v_movreld_b32" {
            let destination = instruction.destination.expect("a destination");
            let Register::Vgpr(base) = destination.register else {
                panic!("{instruction:?}");
            };
            let index = usize::from(base) + self.scalar[M0] as usize;
            if self.on() && index < self.vector.len() {
                self.vector[index] = words[0];
            }
            return "";
        }
        if name != "v_movrels_b32" {
            return name;
        }
        let Register::Vgpr(base) = instruction.sources[0].register else {
            panic!("{instruction:?}");
        };
        let index = usize::from(base) + self.scalar[M0] as usize;
        words[0] = self.vector.get(index).copied().unwrap_or(0);
        "v_mov_b32"
    }
}
