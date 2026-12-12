//! Which first-half values the second half of a cut (`cut.rs`) computes again, and which the
//! first carries to it through the group-memory buffer.
//!
//! A value is computed again only where that gives what the first half found: it is a
//! constant, or outside every loop and of a kind that reads nothing the first dispatch may
//! have changed and nothing of another thread (arithmetic, compares and selects, the entry's
//! inputs and user data, descriptors, and buffer or image reads through a kind of resource the
//! program never writes), with every operand computed again too. Every other value the
//! second half needs (shared loads, what an update found, cross-lane reads, loop values,
//! guest reads) is carried as the first half found it, which is sound for any program.

use crate::model::{Operation, Program, ValueId, ValueKind, ValueType};

/// The resource values the program writes through, by what they are.
fn written(program: &Program) -> Vec<&ValueKind> {
    let kind = |id: &ValueId| program.values.get(id.0 as usize).map(|it| &it.kind);
    let block = program.block.iter();
    block
        .filter_map(|operation| match operation {
            Operation::StoreDword { resource, .. } => kind(resource),
            Operation::StoreTexel { image, .. } | Operation::AtomicTexel { image, .. } => {
                kind(image)
            }
            _ => None,
        })
        .collect()
}

/// For each value before `after`, whether the second half computes it again.
pub(super) fn computed_again(program: &Program, after: u32) -> Vec<bool> {
    let written = written(program);
    let kind = |id: &ValueId| program.values.get(id.0 as usize).map(|it| &it.kind);
    let writes = |id: &ValueId| kind(id).is_some_and(|kind| written.contains(&kind));
    let looped = |value: u32| (program.loops.iter()).any(|it| it.values.contains(&value));
    let mut again: Vec<bool> = Vec::with_capacity(after as usize);
    for (index, value) in program.values.iter().enumerate().take(after as usize) {
        let local = match &value.kind {
            ValueKind::Constant(_) => {
                again.push(true);
                continue;
            }
            ValueKind::BufferWord { buffer, .. } => !writes(buffer),
            ValueKind::Texel { image, .. }
            | ValueKind::Sample { image, .. }
            | ValueKind::ImageInfo { image, .. } => !writes(image),
            kind => matches!(
                kind,
                ValueKind::Flag(_)
                    | ValueKind::Input(_)
                    | ValueKind::UserData(_)
                    | ValueKind::TableWord(_)
                    | ValueKind::Unary { .. }
                    | ValueKind::Binary { .. }
                    | ValueKind::Ternary { .. }
                    | ValueKind::Double(..)
                    | ValueKind::Compare { .. }
                    | ValueKind::Logic { .. }
                    | ValueKind::LogicNot { .. }
                    | ValueKind::Select { .. }
                    | ValueKind::Extract { .. }
                    | ValueKind::Buffer { .. }
                    | ValueKind::BuiltBuffer { .. }
                    | ValueKind::BuiltSampler { .. }
                    | ValueKind::Image { .. }
                    | ValueKind::BuiltImage { .. }
                    | ValueKind::TableImage { .. }
                    | ValueKind::Sampler { .. }
                    | ValueKind::TableSampler(..)
            ),
        };
        let operands = value.kind.operands();
        let ready = operands
            .iter()
            .all(|it| again.get(it.0 as usize) == Some(&true));
        again.push(local && ready && !looped(index as u32));
    }
    again
}

/// Whether a value of `ty` can be carried: one word, or a lane bit (as 0 or 1).
pub(super) fn carriable(ty: ValueType) -> bool {
    matches!(ty, ValueType::U32 | ValueType::Bool)
}
