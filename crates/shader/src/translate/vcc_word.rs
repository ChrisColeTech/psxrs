//! A gfx7 wave-64 compute program's scalar op reads VCC as the 32-bit integer mask the register
//! holds on the console: lanes 0-31 (`VccLo`) or 32-63 (`VccHi`). The translator follows one
//! lane, so VCC is the lane's bit; the word is collected from every lane's bit by the emitted
//! exchange (`WaveMask`, `backend/spirv/wave_first.rs`) which every invocation reads as one
//! value. The group's loops must turn together for the exchange's barriers, as `FirstLaneWave`
//! does (`dpp.rs` `lanes_together`).

use super::Translator;
use crate::constants::WAVE64_LANES;
use crate::model::{Error, Generation, Instruction, Operand, ShaderStage, ValueId, ValueKind};

impl Translator<'_> {
    /// A `VccLo` or `VccHi` read as an integer in a gfx7 wave-64 compute program: the mask
    /// word's `half` (`VccLo` the low 32 lanes, `VccHi` the high), or `None` for any other
    /// case, to be refused by the caller.
    pub(super) fn vcc_word(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
        on: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        let (generation, wave) = (self.binary.generation, self.binary.registers.wave_size);
        let compute = self.binary.stage == ShaderStage::Compute;
        if generation != Generation::Gfx7 || wave != WAVE64_LANES || !compute {
            return Ok(None);
        }
        let half = match operand {
            Operand::VccLo => 0,
            Operand::VccHi => 1,
            _ => return Ok(None),
        };
        self.lanes_together(instruction, false)?;
        Ok(Some(self.word(ValueKind::WaveMask(on, half))?))
    }
}
