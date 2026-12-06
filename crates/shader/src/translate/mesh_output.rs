//! A mesh program's `s_sendmsg GS_ALLOC_REQ` (message 9, operation 0, stream 0): M0 holds
//! how many primitives (bits 0-8) and vertices (bits 12-20) its subgroup outputs. It is the
//! scalar unit's, so a wave sends it whenever it gets there, whatever EXEC holds: its guard is
//! the block's predicate. The module keeps the counts for the workgroup and declares its
//! outputs with them once every invocation has finished (`backend/spirv/mesh.rs`). Any other
//! message, and this one outside a mesh program, has no rule.

use crate::constants::FIELD_OPERAND;
use crate::model::{Control, ValueId};
use crate::model::{Error, ExportTarget, Instruction, Operand, Operation, ShaderStage};
use crate::translate::Translator;

/// `GS_ALLOC_REQ` as the lowering packs it: id 9, operation 0, stream 0.
const ALLOCATION_REQUEST: u16 = 9;

impl Translator<'_> {
    pub(in crate::translate) fn message(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let mesh = self.binary.stage == ShaderStage::Mesh;
        if instruction.control != Control::Immediate(ALLOCATION_REQUEST) || !mesh {
            let reason = format!(
                "message {:?} in a {:?} program has no rule",
                instruction.control, self.binary.stage
            );
            return Err(self.error(instruction, FIELD_OPERAND, reason));
        }
        self.check_effect(instruction)?;
        let counts = self.read(instruction, Operand::M0)?;
        let guard: Option<ValueId> = (self.known(self.active) != Some(true)).then_some(self.active);
        self.program.block.push(Operation::Export {
            target: ExportTarget::MeshCounts,
            values: [Some(counts), None, None, None],
            guard,
        });
        Ok(())
    }
}
