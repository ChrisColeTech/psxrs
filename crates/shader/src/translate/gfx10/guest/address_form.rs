//! What an address is made of, as the dispatch's check can know it (`thread_address.rs`): the
//! accesses it can't place are the module's to range-check (`inline_range.rs`).

use std::collections::HashMap;

use crate::model::{BinaryOp as Op, Input, ValueId, ValueKind};
use crate::translate::Translator;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Form {
    /// Constants and what the draw works out.
    Draw,
    /// A sum of thread numbers times factors the draw knows.
    Linear,
    /// Anything else.
    Data,
}

impl Translator<'_> {
    /// Whether `id` is more than the dispatch's words and the thread's numbers make.
    pub(super) fn is_data(&self, id: ValueId) -> bool {
        self.form(id, &mut HashMap::new()) == Form::Data
    }

    fn form(&self, id: ValueId, memo: &mut HashMap<ValueId, Form>) -> Form {
        if let Some(found) = memo.get(&id) {
            return *found;
        }
        let Some(value) = self.program.values.get(id.0 as usize) else {
            return Form::Data;
        };
        let mut all = |operands: Vec<ValueId>| -> Vec<Form> {
            operands.iter().map(|it| self.form(*it, memo)).collect()
        };
        let found = match &value.kind {
            ValueKind::Constant(_)
            | ValueKind::Flag(_)
            | ValueKind::UserData(_)
            | ValueKind::TableWord(_) => Form::Draw,
            ValueKind::Input(Input::ThreadId(_) | Input::GroupId(_)) => Form::Linear,
            ValueKind::PointerWord { .. }
            | ValueKind::BufferWord { .. }
            | ValueKind::Unary { .. }
            | ValueKind::Compare { .. }
            | ValueKind::Logic { .. }
            | ValueKind::LogicNot { .. }
            | ValueKind::Select { .. } => {
                match all(value.kind.operands())
                    .iter()
                    .all(|it| *it == Form::Draw)
                {
                    true => Form::Draw,
                    false => Form::Data,
                }
            }
            ValueKind::Binary { op, left, right } => {
                let forms = all(vec![*left, *right]);
                match (forms[0], forms[1], op) {
                    (Form::Draw, Form::Draw, _) => Form::Draw,
                    (Form::Data, ..) | (_, Form::Data, _) => Form::Data,
                    (_, _, Op::Add | Op::Subtract) => Form::Linear,
                    (Form::Linear, Form::Linear, _) => Form::Data,
                    (_, _, Op::Multiply) => Form::Linear,
                    (_, Form::Draw, Op::ShiftLeft | Op::ShiftRightLogical) => Form::Linear,
                    _ => Form::Data,
                }
            }
            _ => Form::Data,
        };
        memo.insert(id, found);
        found
    }
}
