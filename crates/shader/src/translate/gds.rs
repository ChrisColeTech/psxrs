//! The Global Data Share (GDS): the console's own memory, one storage buffer kept on the
//! device across dispatches. A gfx7 compute program uses it for its stream-compaction tail:
//! `ds_append` returns the shared counter's value and adds one for every active lane. The
//! module's own atomic gives every lane a distinct value, so the `v_mbcnt_*` chain the compiler
//! adds (the lane's place in the wave) collapses to the value (`gfx10/vector_ops.rs`).
//!
//! reference-matched: shadPS4 `frontend/translate/data_share.cpp:364-370` (`DS_APPEND`: the
//! byte offset is M0's upper 16 bits plus `(offset1 << 8) + offset0`, and the append is
//! `DataAppend(offset >> 2)`); `ir/passes/resource_patching_pass.cpp:456-464` (`DataAppend`
//! becomes a `BufferAtomicIAdd` on a GDS storage buffer), `:398-454`
//! (`RemoveAppendBufferLaneOffset` drops the lane's `v_mbcnt` offset).

use super::Translator;
use crate::constants::BYTE_TO_DWORD_SHIFT;
use crate::model::{BinaryOp, Control, Error, Instruction, Operand, SharedOp};

impl Translator<'_> {
    /// `ds_append`: `prev = gds[(M0[16:32] + offset) >> 2]`, then the counter goes one up, in
    /// every active lane. The result is `prev`, in `Program::appends` for the `v_mbcnt_*`
    /// collapse.
    pub(super) fn gds_append(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let offset = match instruction.control {
            Control::Immediate(offset) => u32::from(offset),
            _ => 0,
        };
        let m0 = self.read(instruction, Operand::M0)?;
        let base = self.with(BinaryOp::ShiftRightLogical, m0, 16)?;
        let base = self.with(BinaryOp::And, base, 0xffff)?;
        let offset = self.constant(offset)?;
        let bytes = self.binary(BinaryOp::Add, base, offset)?;
        let dword = self.with(BinaryOp::ShiftRightLogical, bytes, BYTE_TO_DWORD_SHIFT)?;
        let one = self.constant(1)?;
        let found = self.shared_update(instruction, SharedOp::Add, dword, one, true, true)?;
        if let Some(found) = found {
            self.program.appends.push(found);
            self.write(instruction, instruction.destination, found)?;
        }
        Ok(())
    }
}
