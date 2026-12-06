//! `v_movrels_b32`: a move from VGPR source + M0 (RDNA ISA, "VGPR indexing").

use shader::gfx10::{Instruction, Register};

use super::{M0, Machine};

impl Machine<'_> {
    /// For `v_movrels_b32`, puts the register it names in `words[0]` and answers the plain
    /// move that writes it; any other operation is left as it is. Past the register file
    /// reads 0, as the translation does.
    pub(super) fn relative(
        &self,
        instruction: &Instruction,
        name: &'static str,
        words: &mut [u32; 3],
    ) -> &'static str {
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
