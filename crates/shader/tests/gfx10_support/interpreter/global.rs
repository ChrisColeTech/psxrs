//! `global_load_dword*` with a scalar base, from the ISA text: the SGPR pair, plus the VGPR
//! zero-extended, plus the 12-bit offset sign-extended, all 64-bit.

use shader::gfx10::{Control, Instruction};

use super::Machine;

impl Machine<'_> {
    pub(super) fn global_load(&mut self, instruction: &Instruction, count: usize) {
        if !self.on() {
            return;
        }
        let base = self.long(&instruction.sources[1]);
        let offset = u64::from(self.word(&instruction.sources[0]));
        let Control::Immediate(encoded) = instruction.control else {
            panic!("{instruction:?}");
        };
        let immediate = i64::from((i32::from(encoded) << 20) >> 20);
        let address = base.wrapping_add(offset).wrapping_add_signed(immediate);
        let shader::gfx10::Register::Vgpr(first) =
            instruction.destination.expect("a destination").register
        else {
            panic!("{instruction:?}");
        };
        let loaded: Vec<u32> = (0..count as u64)
            .map(|index| self.world.memory(address + 4 * index))
            .collect();
        for (index, word) in loaded.into_iter().enumerate() {
            self.vector[usize::from(first) + index] = word;
        }
    }
}
