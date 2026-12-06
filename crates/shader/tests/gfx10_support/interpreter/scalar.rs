use shader::gfx10::{Control, Instruction, Register};

use super::{EXEC, Machine};

impl Machine<'_> {
    /// Consecutive dwords from memory. Every part of the address is in bytes, and the ISA
    /// text ignores the low two bits of each one, not of their sum.
    fn load(&mut self, instruction: &Instruction, count: usize, buffer: bool) {
        let Control::ScalarMemory { offset, .. } = instruction.control else {
            panic!("{instruction:?}");
        };
        let mut base = self.long(&instruction.sources[0]);
        if buffer {
            // A V#'s address is its low 48 bits.
            base &= 0xffff_ffff_ffff;
        }
        // The register and the constant are added, then the address's two low bits are
        // dropped (the ISA text); a V#'s base is a whole dword.
        let register = i64::from(self.word(&instruction.sources[1]));
        let bytes = (register + i64::from(offset)) & !3;
        let start = (base & !3).wrapping_add_signed(bytes);
        let first = Self::number(instruction.destination.expect("a destination").register);
        for index in 0..count {
            let address = start.wrapping_add(4 * index as u64);
            self.scalar[first + index] = self.world.memory(address);
        }
    }

    pub fn scalar_operation(&mut self, instruction: &Instruction) {
        if self.more_scalar(instruction) {
            return;
        }
        let name = instruction.mnemonic();
        for (prefix, buffer) in [("s_load_dword", false), ("s_buffer_load_dword", true)] {
            if let Some(width) = name.strip_prefix(prefix) {
                let count = width
                    .strip_prefix('x')
                    .map_or(1, |x| x.parse().expect("width"));
                return self.load(instruction, count, buffer);
            }
        }
        if let Control::Immediate(immediate) = instruction.control
            && name.ends_with("k_i32")
        {
            // SOPK: the destination and the sign-extended immediate.
            let number = Self::number(instruction.destination.expect("a destination").register);
            let (old, value) = (self.scalar[number] as i32, i32::from(immediate as i16));
            self.scalar[number] = match name {
                "s_movk_i32" => value,
                "s_addk_i32" => {
                    let (sum, overflow) = old.overflowing_add(value);
                    self.scc = overflow;
                    sum
                }
                "s_mulk_i32" => old.wrapping_mul(value),
                other => panic!("{other}"),
            } as u32;
            return;
        }
        let sources = &instruction.sources;
        if let Some(compare) = name.strip_prefix("s_cmp_") {
            let (a, b) = (self.word(&sources[0]), self.word(&sources[1]));
            self.scc = match compare {
                "eq_u32" => a == b,
                "lg_u32" => a != b,
                "lt_u32" => a < b,
                "lt_i32" => (a as i32) < b as i32,
                other => panic!("s_cmp_{other}"),
            };
            return;
        }
        let destination = instruction.destination.expect("a destination").register;
        assert_ne!(destination, Register::Null);
        let number = Self::number(destination);
        if name.ends_with("_b64") {
            let a = self.long(&sources[0]);
            let exec = self.wide(EXEC);
            let result = match name {
                "s_mov_b64" => return self.set_wide(number, a),
                "s_lshr_b64" => a >> (self.word(&sources[1]) & 63),
                "s_lshl_b64" => a << (self.word(&sources[1]) & 63),
                // The other lanes of the quad are not followed, so they stay off.
                "s_wqm_b64" => a,
                "s_quadmask_b64" => {
                    (0..16).fold(0, |all, q| all | u64::from(a >> (4 * q) & 15 != 0) << q)
                }
                "s_and_saveexec_b64" => {
                    self.set_wide(number, exec);
                    self.set_wide(EXEC, a & exec);
                    self.scc = a & exec != 0;
                    return;
                }
                "s_cselect_b64" => {
                    let chosen = if self.scc { a } else { self.long(&sources[1]) };
                    return self.set_wide(number, chosen);
                }
                "s_or_b64" => a | self.long(&sources[1]),
                "s_and_b64" => a & self.long(&sources[1]),
                "s_andn2_b64" => a & !self.long(&sources[1]),
                other => panic!("{other}"),
            };
            self.set_wide(number, result);
            self.scc = result != 0;
            return;
        }
        if name == "s_bfe_u64" {
            let field = self.word(&sources[1]);
            let kept = (1_u128 << (field >> 16 & 127)) - 1;
            let shifted = u128::from(self.long(&sources[0]) >> (field & 63));
            let result = (shifted & kept) as u64;
            self.scc = result != 0;
            return self.set_wide(number, result);
        }
        let a = self.word(&sources[0]);
        let b = sources.get(1).map_or(0, |source| self.word(source));
        let (result, scc) = match name {
            "s_lshl4_add_u32" => {
                let sum = (u64::from(a) << 4) + u64::from(b);
                (sum as u32, sum >> 32 != 0)
            }
            "s_mul_i32" => (a.wrapping_mul(b), self.scc),
            "s_bfm_b32" => (((1_u32 << (a & 31)) - 1) << (b & 31), self.scc),
            "s_mul_hi_u32" => (((u64::from(a) * u64::from(b)) >> 32) as u32, self.scc),
            "s_xor_b32" => (a ^ b, a ^ b != 0),
            "s_lshr_b32" => (a >> (b & 31), a >> (b & 31) != 0),
            "s_mov_b32" => (a, self.scc),
            "s_cselect_b32" => (if self.scc { a } else { b }, self.scc),
            "s_add_i32" => {
                let (sum, overflow) = (a as i32).overflowing_add(b as i32);
                (sum as u32, overflow)
            }
            "s_sub_i32" => {
                let (difference, overflow) = (a as i32).overflowing_sub(b as i32);
                (difference as u32, overflow)
            }
            "s_bfe_u32" => {
                let (first, width) = (b & 31, b >> 16 & 127);
                let kept = (1_u64 << width.min(32)) - 1;
                let field = u64::from(a >> first) & kept;
                (field as u32, field != 0)
            }
            "s_and_b32" => (a & b, a & b != 0),
            "s_or_b32" => (a | b, a | b != 0),
            "s_lshl_b32" => (a << (b & 31), a << (b & 31) != 0),
            other => panic!("{other}"),
        };
        self.scalar[number] = result;
        self.scc = scc;
    }
}
