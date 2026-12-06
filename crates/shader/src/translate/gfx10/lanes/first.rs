//! `v_readfirstlane_b32` as the first lane computes it, where that lane is known: in a compute
//! or mesh program whose group is one row, lane `n` of a wave is thread `w * size + n`
//! (`translate/wave.rs`), so with EXEC every lane the first lane on is the wave's lane 0,
//! thread `id & !(size - 1)`. GTA VI's mesh programs read a meshlet record at an index made from
//! the thread's number and take its counts with `v_readfirstlane_b32` before `GS_ALLOC_REQ`.
//!
//! The value is computed again with the thread's number replaced by lane 0's. That is lane 0's
//! register when the translator's view of lane 0 is the hardware's: lane 0 runs the reading
//! block, which holds when the block's predicate is the same in every lane (the followed lane
//! runs it). Only words, compares, logic, selects and memory reads are computed again; memory
//! is read again at lane 0's place, so it counts only in a program that writes no memory
//! (`translate/unwritten_memory.rs`, noted by the caller). Anything else that depends on the
//! thread's number (shared memory, loop variables, samples) is refused.

use std::collections::HashMap;

use crate::model::{BinaryOp, Error, Input, ShaderStage, ValueId, ValueKind};
use crate::translate::Translator;

/// At most this many values are computed again.
const VALUES: usize = 4096;

impl Translator<'_> {
    /// `value` as lane 0 of the wave has it, when that is known.
    pub(super) fn at_first_lane(&mut self, value: ValueId) -> Result<Option<ValueId>, Error> {
        let group = matches!(self.binary.stage, ShaderStage::Compute | ShaderStage::Mesh);
        let [_, height, depth] = self.binary.registers.workgroup_size;
        let exec = self.in_exec()?;
        let every_lane_on = self.known(exec) == Some(true);
        if !group || height > 1 || depth > 1 || !every_lane_on {
            return Ok(None);
        }
        if !self.same_in_every_lane(self.active, None)? {
            return Ok(None);
        }
        let id = self.word(ValueKind::Input(Input::ThreadId(0)))?;
        let lanes = self.binary.registers.wave_size;
        let first = self.with(BinaryOp::And, id, !(lanes - 1))?;
        let mut done = HashMap::new();
        self.again(value, first, &mut done)
    }

    /// `id` computed again with lane 0's thread number `first`; `done` holds what was.
    fn again(
        &mut self,
        id: ValueId,
        first: ValueId,
        done: &mut HashMap<ValueId, Option<ValueId>>,
    ) -> Result<Option<ValueId>, Error> {
        if let Some(found) = done.get(&id) {
            return Ok(*found);
        }
        if done.len() > VALUES {
            return Ok(None);
        }
        let value = self.program.value(id)?.clone();
        let operands = value.kind.operands();
        let mut moved = Vec::with_capacity(operands.len());
        for operand in &operands {
            match self.again(*operand, first, done)? {
                Some(again) => moved.push(again),
                None => {
                    done.insert(id, None);
                    return Ok(None);
                }
            }
        }
        let found = match value.kind {
            ValueKind::Input(Input::ThreadId(0)) => Some(first),
            // Values every lane of the wave has.
            ValueKind::Constant(_)
            | ValueKind::Flag(_)
            | ValueKind::UserData(_)
            | ValueKind::TableWord(_)
            | ValueKind::Input(Input::GroupId(_) | Input::MeshWaveInfo)
            | ValueKind::Buffer { .. }
            | ValueKind::BuiltBuffer { .. }
            | ValueKind::Image { .. }
            | ValueKind::BuiltImage { .. }
            | ValueKind::Sampler { .. }
            | ValueKind::BuiltSampler { .. }
            | ValueKind::FetchedBuffer { .. }
            | ValueKind::FetchedWord { .. } => Some(id),
            // A shared word read at one dword by every lane (`quiet_shared.rs`).
            ValueKind::SharedWord { .. } if moved == operands && self.quiet_shared() => Some(id),
            // Memory only where no thread writes it (the caller notes the read): each
            // invocation reads it again, at lane 0's address, at another time than lane 0.
            ref kind if is_memory(kind) && self.memory_place(kind).is_none() => None,
            kind => match rebuilt(&kind, &moved) {
                Some(_) if moved == operands => Some(id),
                Some(kind) => Some(self.program.add_value(value.ty, kind)?),
                None => None,
            },
        };
        done.insert(id, found);
        Ok(found)
    }
}

/// Whether `kind` reads the console's memory.
fn is_memory(kind: &ValueKind) -> bool {
    matches!(
        kind,
        ValueKind::BufferWord { .. }
            | ValueKind::GuestWord(_)
            | ValueKind::GuestBufferWord { .. }
            | ValueKind::PointerWord { .. }
            | ValueKind::Texel { .. }
    )
}

/// `kind` with `operands` in place of its own, for the kinds computed again.
fn rebuilt(kind: &ValueKind, operands: &[ValueId]) -> Option<ValueKind> {
    let at = |index: usize| operands.get(index).copied();
    Some(match kind {
        ValueKind::Unary { op, .. } => ValueKind::Unary {
            op: *op,
            value: at(0)?,
        },
        ValueKind::Binary { op, .. } => ValueKind::Binary {
            op: *op,
            left: at(0)?,
            right: at(1)?,
        },
        ValueKind::Ternary { op, .. } => ValueKind::Ternary {
            op: *op,
            operands: [at(0)?, at(1)?, at(2)?],
        },
        ValueKind::Compare { domain, mask, .. } => ValueKind::Compare {
            domain: *domain,
            mask: *mask,
            left: at(0)?,
            right: at(1)?,
        },
        ValueKind::Logic { op, .. } => ValueKind::Logic {
            op: *op,
            left: at(0)?,
            right: at(1)?,
        },
        ValueKind::LogicNot { .. } => ValueKind::LogicNot { value: at(0)? },
        ValueKind::Select { .. } => ValueKind::Select {
            condition: at(0)?,
            if_true: at(1)?,
            if_false: at(2)?,
        },
        ValueKind::BufferWord { .. } => ValueKind::BufferWord {
            buffer: at(0)?,
            dword: at(1)?,
        },
        ValueKind::GuestWord(_) => ValueKind::GuestWord([at(0)?, at(1)?]),
        ValueKind::GuestBufferWord { .. } => ValueKind::GuestBufferWord {
            address: [at(0)?, at(1)?],
            inside: at(2)?,
            unruled: at(3)?,
        },
        _ => return None,
    })
}
