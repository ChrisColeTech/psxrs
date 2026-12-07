//! 16-bit integer operations from the ISA text: the sources are 16-bit numbers (a half of the
//! register by `op_sel`, or the SDWA select's low 16 bits), the arithmetic wraps, a shift takes
//! the low four bits of its amount, and the result is the low 16 bits, in the half `op_sel`
//! bit 3 names with the other half kept. The compares order the two numbers by their sign
//! (`_i16`) or without it (`_u16`).

use shader::gfx10::{Control, Instruction, Register};

use super::vector::selected;
use super::{EXEC, Machine};

impl Machine<'_> {
    /// Runs `name` when it is one of these, and says whether it was.
    pub(super) fn int16(&mut self, instruction: &Instruction, name: &str) -> bool {
        let signed = name.ends_with("_i16");
        if !(signed || name.ends_with("_u16") || name.ends_with("_b16")) {
            return false;
        }
        let halves = match instruction.control {
            Control::Output { halves, .. } => halves,
            _ => 0,
        };
        let sdwa = matches!(instruction.control, Control::Sdwa(_));
        let source = |this: &Self, index: usize| -> u32 {
            let word = selected(instruction, index, this.word(&instruction.sources[index]));
            match sdwa {
                true => word & 0xffff,
                false => (word >> (16 * u32::from(halves >> index & 1))) & 0xffff,
            }
        };
        let (a, b) = (source(self, 0), source(self, 1));
        let (sa, sb) = (a as u16 as i16, b as u16 as i16);
        if let Some(outcome) = name.strip_prefix("v_cmpx_").or(name.strip_prefix("v_cmp_")) {
            let order = match signed {
                true => sa.cmp(&sb),
                false => (a as u16).cmp(&(b as u16)),
            };
            let holds = self.on()
                && match outcome.split('_').next().expect("an outcome") {
                    "lt" => order.is_lt(),
                    "eq" => order.is_eq(),
                    "le" => order.is_le(),
                    "gt" => order.is_gt(),
                    "ne" => order.is_ne(),
                    "ge" => order.is_ge(),
                    other => panic!("{other}"),
                };
            let mask = match name.starts_with("v_cmpx_") {
                true => EXEC,
                false => Self::number(instruction.destination.expect("a mask").register),
            };
            self.set_mask(mask, u64::from(holds));
            return true;
        }
        let amount = (a & 15) as u32;
        let value: u32 = match name {
            "v_add_nc_u16" | "v_add_nc_i16" => a.wrapping_add(b),
            "v_sub_nc_u16" | "v_sub_nc_i16" => a.wrapping_sub(b),
            "v_mul_lo_u16" => a.wrapping_mul(b),
            "v_lshrrev_b16" => b >> amount,
            "v_lshlrev_b16" => b << amount,
            "v_ashrrev_i16" => (sb >> amount) as u32,
            "v_max_u16" => a.max(b),
            "v_min_u16" => a.min(b),
            "v_max_i16" => sa.max(sb) as u32,
            "v_min_i16" => sa.min(sb) as u32,
            other => panic!("{other}"),
        };
        let destination = instruction.destination.expect("a destination");
        let Register::Vgpr(number) = destination.register else {
            panic!("{destination:?}");
        };
        let old = self.vector[usize::from(number)];
        let half = value & 0xffff;
        let placed = match halves >> 3 & 1 != 0 {
            true => old & 0xffff | half << 16,
            false => old & 0xffff_0000 | half,
        };
        self.set_vector(&destination, 0, placed);
        true
    }
}
