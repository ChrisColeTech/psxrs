//! Which store a draw's pixel program may make (`lib.rs::compile_once`).
//!
//! A gfx7 draw has no dispatch to check the places of a store. Its stores are one pixel per
//! invocation to the image or buffer its descriptor names: the module bounds each texel
//! coordinate, and the draw binds that image (and writes it back) or the buffer's guest
//! memory itself (`docs/waves/M7.md` §20). A store in any other program is still refused by
//! name, as a buffer atomic in a draw is.

use crate::model::{Operation, Program, ShaderBinary, ShaderStage, writes_memory};

/// Whether this is a gfx7 draw whose pixel program makes only the stores a draw has a rule
/// for: `image_store` and a plain dword store.
pub(crate) fn draw_store(binary: &ShaderBinary, program: &Program) -> bool {
    let draw = binary.generation == crate::model::Generation::Gfx7
        && binary.stage == ShaderStage::Pixel
        && binary.registers.dispatch.is_none();
    let stored = |operation: &Operation| {
        matches!(
            operation,
            Operation::StoreTexel { .. } | Operation::StoreDword { update: None, .. }
        )
    };
    draw && program
        .block
        .iter()
        .all(|operation| stored(operation) || !writes_memory(operation))
}
