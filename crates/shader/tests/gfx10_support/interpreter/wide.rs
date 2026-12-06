//! The 64-bit shifts (`v_lshlrev_b64`, `v_lshrrev_b64`, `v_ashrrev_i64`), from the ISA text:
//! the second source's 64 bits shifted by the first's low six.

use shader::gfx10::{Instruction, Register};

use super::Machine;

impl Machine<'_> {
    /// Runs a 64-bit shift; false for any other instruction.
    pub(super) fn wide_shift(&mut self, instruction: &Instruction) -> bool {
        let name = instruction.mnemonic();
        if !matches!(name, "v_lshlrev_b64" | "v_lshrrev_b64" | "v_ashrrev_i64") {
            return false;
        }
        let amount = self.word(&instruction.sources[0]) & 63;
        let source = &instruction.sources[1];
        let value = match source.register {
            Register::Vgpr(number) => {
                let low = usize::from(number);
                u64::from(self.vector[low + 1]) << 32 | u64::from(self.vector[low])
            }
            _ => self.long(source),
        };
        let result = match name {
            "v_lshlrev_b64" => value << amount,
            "v_lshrrev_b64" => value >> amount,
            _ => ((value as i64) >> amount) as u64,
        };
        let destination = instruction.destination.expect("a destination");
        self.set_vector(&destination, 0, result as u32);
        self.set_vector(&destination, 1, (result >> 32) as u32);
        true
    }
}
