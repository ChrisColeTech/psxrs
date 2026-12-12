//! The two halves of a cut program (`passes/cut.rs`) and the buffer that joins them. Group `g`
//! (numbered x first, `x + nx·(y + ny·z)`) has `dwords + carried · threads` dwords from
//! `g` times that: its shared memory as it was at the last barrier, then the carried values,
//! value `k` of thread `t` at `dwords + k · threads + t` (a lane bit as 0 or 1).
//!
//! **The first half** keeps its `Workgroup` array. At its end, after its last barrier, each
//! thread copies the dwords `t`, `t + threads`, ... (`t` its index in the group) to the
//! buffer, and stores its carried values. **The second half** has no `Workgroup` array: every
//! shared access is in the buffer, with the same bound (an index past the group's dwords reads
//! 0, writes nothing), and each carried value is loaded where the first half's was made.

use rspirv::dr::Operand;
use rspirv::spirv::{BuiltIn, Decoration, Op, SelectionControl, StorageClass, Word};

use super::{Emitter, backend_error};
use crate::constants::STORAGE_DESCRIPTOR_SET;
use crate::model::Error;

/// Which half of a cut program a module is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Half {
    First,
    Second,
}

/// A half, its group-memory buffer's binding, and the values the first carries to the second.
pub(crate) type CutHalf<'a> = (Half, u32, &'a [u32]);

impl Emitter<'_> {
    /// The group-memory buffer, for a half; in the second half it is the shared memory, and
    /// true is returned (no `Workgroup` array is declared).
    pub(super) fn declare_group_buffer(&mut self, dwords: u32) -> bool {
        let Some((half, binding, _)) = self.half else {
            return false;
        };
        let (block_pointer, element) = self.buffer_types();
        let class = StorageClass::StorageBuffer;
        let variable = self.builder.variable(block_pointer, None, class, None);
        let set = [Operand::LiteralBit32(STORAGE_DESCRIPTOR_SET)];
        self.builder
            .decorate(variable, Decoration::DescriptorSet, set);
        let binding = [Operand::LiteralBit32(binding)];
        self.builder
            .decorate(variable, Decoration::Binding, binding);
        let zero = self.builder.constant_bit32(self.types.word, 0);
        self.group_buffer = Some([variable, zero, zero]);
        if half == Half::Second {
            self.shared = Some((variable, element, dwords));
        }
        half == Half::Second
    }

    /// An input built-in of the entry point, declared outside the function, loaded.
    fn group_input(&mut self, built_in: BuiltIn, ty: Word) -> Result<Word, Error> {
        let pointer = (self.builder).type_pointer(None, StorageClass::Input, ty);
        let variable = self.global_variable(pointer, StorageClass::Input);
        let decoration = [Operand::BuiltIn(built_in)];
        self.builder
            .decorate(variable, Decoration::BuiltIn, decoration);
        self.interface.push(variable);
        self.builder
            .load(ty, None, variable, None, [])
            .map_err(backend_error)
    }

    /// The group's threads.
    pub(super) fn group_threads(&self) -> u32 {
        let [x, y, z] = self.binary.registers.workgroup_size;
        x.max(1) * y.max(1) * z.max(1)
    }

    /// The group's first dword in the buffer and the thread's index in its group, worked out
    /// at the function's start.
    pub(super) fn group_base(&mut self) -> Result<(), Error> {
        let (Some([variable, ..]), Some((_, _, dwords))) = (self.group_buffer, self.shared) else {
            return Ok(());
        };
        let carried = self.half.map_or(0, |(_, _, it)| it.len() as u32);
        let (word, word3) = (self.types.word, self.types.word3);
        let group = match self.group_id {
            Some(variable) => {
                (self.builder.load(word3, None, variable, None, [])).map_err(backend_error)?
            }
            None => self.group_input(BuiltIn::WorkgroupId, word3)?,
        };
        let counts = self.group_input(BuiltIn::NumWorkgroups, word3)?;
        let mut axis = |vector, at: u32| {
            (self.builder.composite_extract(word, None, vector, [at])).map_err(backend_error)
        };
        let [x, y, z] = [axis(group, 0)?, axis(group, 1)?, axis(group, 2)?];
        let [width, height] = [axis(counts, 0)?, axis(counts, 1)?];
        let rows = self.instruction(Op::IMul, word, &[height, z])?;
        let rows = self.instruction(Op::IAdd, word, &[rows, y])?;
        let at = self.instruction(Op::IMul, word, &[width, rows])?;
        let at = self.instruction(Op::IAdd, word, &[at, x])?;
        let stride = dwords.saturating_add(carried.saturating_mul(self.group_threads()));
        let length = self.builder.constant_bit32(word, stride);
        let base = self.instruction(Op::IMul, word, &[at, length])?;
        let thread = self.group_input(BuiltIn::LocalInvocationIndex, word)?;
        self.group_buffer = Some([variable, base, thread]);
        Ok(())
    }

    /// Where the group starts in the buffer.
    pub(super) fn group_start(&self) -> Result<Word, Error> {
        let missing = || Error::Spirv("a cut half with no group-memory buffer".into());
        self.group_buffer.map(|it| it[1]).ok_or_else(missing)
    }

    /// A first half's end, after its last barrier: the group's shared memory to the buffer,
    /// and every carried value not stored yet.
    pub(super) fn copy_last_state(&mut self) -> Result<(), Error> {
        if let Some((Half::First, ..)) = self.half {
            self.copy_group_memory()?;
            self.store_carried(true)?;
        }
        Ok(())
    }

    /// Each thread copies its share of the group's shared memory to the buffer.
    fn copy_group_memory(&mut self) -> Result<(), Error> {
        let (Some([buffer, start, thread]), Some((array, element, dwords))) =
            (self.group_buffer, self.shared)
        else {
            return Ok(());
        };
        let word = self.types.word;
        let threads = self.group_threads().min(dwords.max(1));
        let (_, stored) = self.buffer_types();
        let zero = self.builder.constant_bit32(word, 0);
        let length = self.builder.constant_bit32(word, dwords);
        for turn in 0..dwords.div_ceil(threads) {
            let step = self.builder.constant_bit32(word, turn * threads);
            let index = self.instruction(Op::IAdd, word, &[thread, step])?;
            let merge = match (turn + 1) * threads <= dwords {
                true => None,
                false => {
                    let boolean = self.boolean();
                    let inside = self.instruction(Op::ULessThan, boolean, &[index, length])?;
                    let (then, merge) = (self.builder.id(), self.builder.id());
                    let builder = &mut self.builder;
                    (builder.selection_merge(merge, SelectionControl::NONE))
                        .map_err(backend_error)?;
                    (builder.branch_conditional(inside, then, merge, [])).map_err(backend_error)?;
                    builder.begin_block(Some(then)).map_err(backend_error)?;
                    Some(merge)
                }
            };
            let builder = &mut self.builder;
            let from =
                (builder.access_chain(element, None, array, [index])).map_err(backend_error)?;
            let value = builder
                .load(word, None, from, None, [])
                .map_err(backend_error)?;
            let place = self.instruction(Op::IAdd, word, &[start, index])?;
            let builder = &mut self.builder;
            let to = (builder.access_chain(stored, None, buffer, [zero, place]))
                .map_err(backend_error)?;
            builder.store(to, value, None, []).map_err(backend_error)?;
            if let Some(merge) = merge {
                builder.branch(merge).map_err(backend_error)?;
                builder.begin_block(Some(merge)).map_err(backend_error)?;
            }
        }
        Ok(())
    }
}
