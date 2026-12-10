//! Formatted loads (`buffer_load_format_*`) in a dispatch. As in a draw, each load's V# and
//! scalar offset are worked out on the CPU from the dispatch's words (`FormattedLoad`), and the
//! module was compiled for the V#'s shape (`ShaderRegisters::buffer_shapes`); a dispatch
//! whose V# has another shape is refused, and whoever runs it compiles the module again for
//! the shapes it found. The load's binding holds a copy of the bytes it can reach, read before
//! the dispatch runs (`FetchedBuffer::reach`; a dispatch's index is neither a vertex's nor an
//! instance's, so that is up to the V#'s last record). The module reads anywhere in them
//! (`Place::Image`), so the check refuses a dispatch whose stores, or other work's, overlap
//! them: the copy is then what the console would read.

use super::dispatch_memory::{DispatchMemory, DispatchSize};
use super::dispatch_module::{DispatchModule, refuse};
use super::draw_values::{DrawValues, ReadDword};
use super::fetch_plan::needed;
use super::{BufferShape, Error, FetchedBuffer, FetchedWord, MemoryRange};

impl DispatchModule {
    /// The module as compiled for formatted loads of these shapes.
    pub(crate) fn with_buffer_shapes(mut self, shapes: Vec<BufferShape>) -> Self {
        self.buffer_shapes = shapes;
        self
    }

    /// Whether the module was compiled for this dispatch's formatted loads: their V#s have the
    /// shapes it was compiled for, and the dispatch's words alone give them.
    pub fn loads_fit(&self, user_data: &[u32], read: ReadDword<'_>) -> bool {
        let mut values = DrawValues::new(&self.shader.ir, user_data, read, self.generation);
        self.fetched_loads(&mut values).is_ok()
    }

    /// Each formatted load's buffer for this dispatch, by binding.
    pub(super) fn fetched_loads(
        &self,
        values: &mut DrawValues<'_>,
    ) -> Result<Vec<(u32, FetchedBuffer)>, Error> {
        let (program, plan) = (&self.shader.ir, &self.shader.resources);
        let roots = program.formatted.iter();
        let roots = roots.flat_map(|load| load.descriptor.into_iter().chain([load.scalar_offset]));
        for id in needed(program, roots) {
            values.add(id)?;
        }
        let mut found = Vec::new();
        for planned in &plan.fetched {
            let number = planned.load as usize;
            let Some(load) = program.formatted.get(number) else {
                return refuse(format!("formatted load {number} isn't in the program"));
            };
            let word = |id| {
                let text = format!("a word of formatted load {number}'s V# or offset varies");
                values.word(id).ok_or(Error::Dispatch(text))
            };
            let mut descriptor = [0; 4];
            for (slot, id) in descriptor.iter_mut().zip(load.descriptor) {
                *slot = word(id)?;
            }
            let shape = BufferShape::of(descriptor)?;
            if self.buffer_shapes.get(number) != Some(&shape) {
                return refuse(format!(
                    "formatted load {number} was compiled for another V# shape than {descriptor:08x?}"
                ));
            }
            let fetched = FetchedBuffer {
                shape,
                descriptor,
                offset: u32::from(load.offset),
                scalar_offset: word(load.scalar_offset)?,
                index: None,
            };
            found.push((planned.binding, fetched));
        }
        Ok(found)
    }

    /// The memory a formatted load's binding holds a copy of: from its V#'s address, the
    /// bytes it can reach.
    pub(super) fn fetched_memory(load: &FetchedBuffer) -> Result<MemoryRange, Error> {
        let reach = load.reach(&(0..=0), &(0..=0))?;
        Ok(MemoryRange {
            address: load.address(),
            bytes: u64::from(reach),
        })
    }

    /// The loads for this dispatch, each given the memory it reads.
    pub(super) fn fetched_for(
        &self,
        dispatch: &DispatchMemory<'_>,
        values: &mut DrawValues<'_>,
    ) -> Result<Vec<(u32, FetchedBuffer)>, Error> {
        let loads = self.fetched_loads(values)?;
        for (binding, load) in &loads {
            let expected = Self::fetched_memory(load)?;
            let bound = dispatch.bound(*binding)?;
            if bound != expected {
                return refuse(format!(
                    "binding {binding} is given {bound}, and its formatted load reads {expected}"
                ));
            }
        }
        Ok(loads)
    }

    /// The word block's contents: the dispatch's words, each formatted load's (its binding
    /// starts at its buffer), then the thread limits.
    pub(super) fn words(
        &self,
        dispatch: &DispatchMemory<'_>,
        values: &mut DrawValues<'_>,
        loads: &[(u32, FetchedBuffer)],
    ) -> Result<Vec<u32>, Error> {
        let plan = &self.shader.resources;
        let mut words = vec![0; plan.words.len() + plan.fetched.len() * FetchedWord::COUNT];
        for word in &plan.words {
            let Some(slot) = words.get_mut(word.index as usize) else {
                return refuse(format!("word {} is outside the block", word.index));
            };
            *slot = values.at(&word.location)?;
        }
        for (planned, (_, load)) in plan.fetched.iter().zip(loads) {
            let first = planned.first_word as usize;
            let Some(slots) = words.get_mut(first..first + FetchedWord::COUNT) else {
                return refuse(format!("word {first} is outside the block"));
            };
            slots.copy_from_slice(&load.words(0)?);
        }
        if let (Some(first), DispatchSize::Threads(limits)) = (plan.thread_limits, dispatch.size) {
            if first as usize != words.len() {
                return refuse(format!("the thread limits are at word {first}"));
            }
            words.extend(limits);
        }
        if let Some(first) = plan.offsets {
            // After the thread limits, whether or not this dispatch's size gives them.
            if (first as usize) < words.len() {
                return refuse(format!("the binding offsets are at word {first}"));
            }
            words.resize(first as usize + plan.buffers.len(), 0);
        }
        Ok(words)
    }
}
