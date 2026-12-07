//! The rest of the scalar operations, from the ISA text: integer forms with their SCC, the
//! inverted logic forms, and the `saveexec`/`wrexec` family at both mask widths.

use shader::gfx10::{Control, Instruction};

use super::{EXEC, Machine};

impl Machine<'_> {
    fn destination(&self, instruction: &Instruction) -> usize {
        Self::number(instruction.destination.expect("a destination").register)
    }

    /// `saveexec` and `wrexec`: the new EXEC from the source and the old one.
    fn exec_form(&mut self, instruction: &Instruction, name: &str) -> bool {
        let Some(form) = name.strip_prefix("s_") else {
            return false;
        };
        let Some((form, width)) = form
            .strip_suffix("_b32")
            .map(|form| (form, 32))
            .or_else(|| form.strip_suffix("_b64").map(|form| (form, 64)))
        else {
            return false;
        };
        let (form, writes_new) =
            match (form.strip_suffix("_saveexec"), form.strip_suffix("_wrexec")) {
                (Some(form), _) => (form, false),
                (_, Some(form)) => (form, true),
                _ => return false,
            };
        let full = if width == 32 {
            u64::from(u32::MAX)
        } else {
            u64::MAX
        };
        let read = |machine: &Self, number| match width {
            32 => u64::from(machine.scalar[number]),
            _ => machine.wide(number),
        };
        let source = match width {
            32 => u64::from(self.word(&instruction.sources[0])),
            _ => self.long(&instruction.sources[0]),
        } & full;
        let exec = read(self, EXEC);
        let new = full
            & match form {
                "and" => source & exec,
                "or" => source | exec,
                "xor" => source ^ exec,
                "andn2" => source & !exec,
                "orn2" => source | !exec,
                "nand" => !(source & exec),
                "nor" => !(source | exec),
                "xnor" => !(source ^ exec),
                "andn1" => !source & exec,
                "orn1" => !source | exec,
                other => panic!("{other}"),
            };
        let number = self.destination(instruction);
        let saved = if writes_new { new } else { exec };
        let write = |machine: &mut Self, number: usize, value: u64| match width {
            32 => machine.scalar[number] = value as u32,
            _ => machine.set_wide(number, value),
        };
        write(self, number, saved);
        write(self, EXEC, new);
        self.scc = new != 0;
        true
    }

    /// Handles the operations here; `false` for the others.
    pub(super) fn more_scalar(&mut self, instruction: &Instruction) -> bool {
        let name = instruction.mnemonic();
        if self.exec_form(instruction, name) {
            return true;
        }
        let sources = &instruction.sources;
        if let (Some(compare), Control::Immediate(immediate)) =
            (name.strip_prefix("s_cmpk_"), instruction.control)
        {
            let a = self.scalar[self.destination(instruction)];
            let signed = i32::from(immediate as i16);
            self.scc = match compare {
                "eq_i32" => a as i32 == signed,
                "lg_i32" => a as i32 != signed,
                "gt_i32" => a as i32 > signed,
                "ge_i32" => a as i32 >= signed,
                "lt_i32" => (a as i32) < signed,
                "le_i32" => a as i32 <= signed,
                "eq_u32" => a == u32::from(immediate),
                "lg_u32" => a != u32::from(immediate),
                "gt_u32" => a > u32::from(immediate),
                "ge_u32" => a >= u32::from(immediate),
                "lt_u32" => a < u32::from(immediate),
                "le_u32" => a <= u32::from(immediate),
                other => panic!("s_cmpk_{other}"),
            };
            return true;
        }
        if let Some(compare) = name
            .strip_prefix("s_cmp_")
            .or(name.strip_prefix("s_bitcmp"))
        {
            let (a, b) = (self.word(&sources[0]), self.word(&sources[1]));
            let (ia, ib) = (a as i32, b as i32);
            self.scc = match compare {
                "eq_i32" => ia == ib,
                "lg_i32" => ia != ib,
                "gt_i32" => ia > ib,
                "ge_i32" => ia >= ib,
                "le_i32" => ia <= ib,
                "gt_u32" => a > b,
                "ge_u32" => a >= b,
                "le_u32" => a <= b,
                "0_b32" => a >> (b & 31) & 1 == 0,
                "1_b32" => a >> (b & 31) & 1 == 1,
                "eq_u64" => self.long(&sources[0]) == self.long(&sources[1]),
                "lg_u64" => self.long(&sources[0]) != self.long(&sources[1]),
                _ => return false,
            };
            return true;
        }
        let number = match instruction.destination {
            Some(_) if !sources.is_empty() => self.destination(instruction),
            _ => return false,
        };
        let a = self.word(&sources[0]);
        let b = sources.get(1).map_or(0, |source| self.word(source));
        let old = self.scalar[number];
        let scc = u32::from(self.scc);
        let (ia, ib) = (a as i32, b as i32);
        let (result, scc) = match name {
            "s_add_u32" => (a.wrapping_add(b), a.checked_add(b).is_none()),
            "s_sub_u32" => (a.wrapping_sub(b), b > a),
            "s_addc_u32" => {
                let sum = u64::from(a) + u64::from(b) + u64::from(scc);
                (sum as u32, sum >> 32 != 0)
            }
            "s_subb_u32" => {
                let difference = i64::from(a) - i64::from(b) - i64::from(scc);
                (difference as u32, difference < 0)
            }
            "s_min_i32" => (ia.min(ib) as u32, ia < ib),
            "s_min_u32" => (a.min(b), a < b),
            "s_max_i32" => (ia.max(ib) as u32, ia > ib),
            "s_max_u32" => (a.max(b), a > b),
            "s_andn2_b32" => (a & !b, a & !b != 0),
            "s_orn2_b32" => (a | !b, a | !b != 0),
            "s_nand_b32" => (!(a & b), !(a & b) != 0),
            "s_nor_b32" => (!(a | b), !(a | b) != 0),
            "s_xnor_b32" => (!(a ^ b), !(a ^ b) != 0),
            "s_ashr_i32" => ((ia >> (b & 31)) as u32, ia >> (b & 31) != 0),
            "s_bfe_i32" => {
                let width = b >> 16 & 0x7f;
                let moved = ia >> (b & 31);
                let field = match width {
                    0 => 0,
                    1..32 => moved << (32 - width) >> (32 - width),
                    _ => moved,
                };
                (field as u32, field != 0)
            }
            "s_absdiff_i32" => {
                let value = ia.wrapping_sub(ib).wrapping_abs() as u32;
                (value, value != 0)
            }
            "s_abs_i32" => (ia.wrapping_abs() as u32, ia != 0),
            "s_lshl1_add_u32" | "s_lshl2_add_u32" | "s_lshl3_add_u32" => {
                let shift = u32::from(name.as_bytes()[6] - b'0');
                let sum = (u64::from(a) << shift) + u64::from(b);
                (sum as u32, sum >> 32 != 0)
            }
            "s_pack_ll_b32_b16" => (a & 0xffff | b << 16, self.scc),
            "s_pack_lh_b32_b16" => (a & 0xffff | b & 0xffff_0000, self.scc),
            "s_pack_hh_b32_b16" => (a >> 16 | b & 0xffff_0000, self.scc),
            "s_mul_hi_i32" => (((i64::from(ia) * i64::from(ib)) >> 32) as u32, self.scc),
            "s_not_b32" => (!a, !a != 0),
            "s_brev_b32" => (a.reverse_bits(), self.scc),
            "s_bcnt1_i32_b32" => (a.count_ones(), a != 0),
            // A quad is four bits: all set when one is, or one result bit for each.
            "s_wqm_b32" => {
                let value = (0..8).fold(0, |all, q| {
                    all | (u32::from(a >> (4 * q) & 15 != 0) * 15) << (4 * q)
                });
                (value, value != 0)
            }
            "s_quadmask_b32" => {
                let value = (0..8).fold(0, |all, q| all | u32::from(a >> (4 * q) & 15 != 0) << q);
                (value, value != 0)
            }
            "s_ff1_i32_b32" => (if a == 0 { u32::MAX } else { a.trailing_zeros() }, self.scc),
            "s_bcnt1_i32_b64" => {
                let count = self.long(&sources[0]).count_ones();
                (count, count != 0)
            }
            "s_ff1_i32_b64" => {
                let all = self.long(&sources[0]);
                let first = if all == 0 {
                    u32::MAX
                } else {
                    all.trailing_zeros()
                };
                (first, self.scc)
            }
            "s_flbit_i32_b32" => (if a == 0 { u32::MAX } else { a.leading_zeros() }, self.scc),
            "s_sext_i32_i8" => (i32::from(a as i8) as u32, self.scc),
            "s_sext_i32_i16" => (i32::from(a as i16) as u32, self.scc),
            "s_bitset0_b32" => (old & !(1 << (a & 31)), self.scc),
            "s_bitset1_b32" => (old | 1 << (a & 31), self.scc),
            "s_cmov_b32" => (if self.scc { a } else { old }, self.scc),
            "s_bfm_b64" => {
                let ones = (1_u128 << (a & 63)) - 1;
                let value = (ones << (b & 63)) as u64;
                self.set_wide(number, value);
                return true;
            }
            "s_not_b64" | "s_xor_b64" | "s_orn2_b64" | "s_nand_b64" | "s_nor_b64"
            | "s_xnor_b64" => {
                let (a, b) = (
                    self.long(&sources[0]),
                    sources.get(1).map_or(0, |s| self.long(s)),
                );
                let value = match name {
                    "s_not_b64" => !a,
                    "s_xor_b64" => a ^ b,
                    "s_orn2_b64" => a | !b,
                    "s_nand_b64" => !(a & b),
                    "s_nor_b64" => !(a | b),
                    _ => !(a ^ b),
                };
                self.set_wide(number, value);
                self.scc = value != 0;
                return true;
            }
            _ => return false,
        };
        self.scalar[number] = result;
        self.scc = scc;
        true
    }
}
