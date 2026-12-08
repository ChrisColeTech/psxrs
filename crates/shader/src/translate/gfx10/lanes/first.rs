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
        let exec = self.in_exec()?;
        let every_lane_on = self.known(exec) == Some(true);
        if !group || !every_lane_on {
            return Ok(None);
        }
        if !self.same_in_every_lane(self.active, None)? {
            return Ok(None);
        }
        let Some(first) = self.first_lane_place()? else {
            return Ok(None);
        };
        let mut done = HashMap::new();
        self.again(value, &first, &mut done)
    }

    /// The thread numbers (x, y, z) of the wave's lane 0, from this thread's own. A group of
    /// one row: the number's low bits cleared. A group of several rows: the linear thread
    /// `x + W (y + H z)` (the order `wave.rs` lays lanes out in) with its low bits cleared,
    /// split again; the sides must be powers of two and the group whole waves.
    fn first_lane_place(&mut self) -> Result<Option<[ValueId; 3]>, Error> {
        let [width, height, depth] = self.binary.registers.workgroup_size;
        let lanes = self.binary.registers.wave_size;
        let x = self.word(ValueKind::Input(Input::ThreadId(0)))?;
        let zero = self.constant(0)?;
        if height == 1 && depth == 1 {
            let first = self.with(BinaryOp::And, x, !(lanes - 1))?;
            return Ok(Some([first, zero, zero]));
        }
        let sides = [width, height, depth];
        let whole = width * height * depth;
        if !sides.iter().all(|side| side.is_power_of_two()) || !whole.is_multiple_of(lanes) {
            return Ok(None);
        }
        let y = self.word(ValueKind::Input(Input::ThreadId(1)))?;
        let z = self.word(ValueKind::Input(Input::ThreadId(2)))?;
        let rows = self.with(BinaryOp::Multiply, z, height)?;
        let rows = self.binary(BinaryOp::Add, y, rows)?;
        let across = self.with(BinaryOp::Multiply, rows, width)?;
        let linear = self.binary(BinaryOp::Add, x, across)?;
        let linear = self.with(BinaryOp::And, linear, !(lanes - 1))?;
        let first_x = self.with(BinaryOp::And, linear, width - 1)?;
        let shifted = self.with(BinaryOp::ShiftRightLogical, linear, width.trailing_zeros())?;
        let first_y = self.with(BinaryOp::And, shifted, height - 1)?;
        let plane = self.with(
            BinaryOp::ShiftRightLogical,
            linear,
            (width * height).trailing_zeros(),
        )?;
        Ok(Some([first_x, first_y, plane]))
    }

    /// `id` computed again with lane 0's thread numbers `first`; `done` holds what was.
    fn again(
        &mut self,
        id: ValueId,
        first: &[ValueId; 3],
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
            ValueKind::Input(Input::ThreadId(axis @ 0..=2)) => Some(first[usize::from(axis)]),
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
