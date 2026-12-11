//! A compute module, whose words only a checked dispatch can have.
//!
//! **Why.** A console runs a wave's lanes together, one instruction at a time. Here each
//! thread runs by itself, and Vulkan leaves a race between two threads undefined. So a
//! dispatch is refused unless all of these hold:
//!
//! 1. Nothing it stores to overlaps anything it loads, its own tables included, or anything
//!    other unsynchronised work uses. Nor does anything it loads overlap what such work
//!    writes. So a loaded value, and a branch on one, can't depend on when a thread runs.
//! 2. No two threads store to the same byte, so it can't matter whose store comes last.
//! 3. Every access is in range, by its V#'s rule and in its binding.
//!
//! Bindings are compared by address, because any two may be the same memory. All of it
//! depends on the dispatch, so each one is checked, however often its module is used.

use std::collections::BTreeMap;

use super::dispatch_approval::{CheckedDispatch, DispatchInputs};
use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::{DispatchMemory, DispatchSize};
use super::dispatch_own_dwords::robust_used;
use super::draw_values::{DrawValues, ReadDword};
use super::memory_access::MemoryAccess;
use super::thread_address::AXES;
use super::{
    BufferShape, CompiledShader, Error, Generation, Program, ResourcePlan, TexelNumber, ValueId,
};

/// A compute program's module and what it accesses. `check` is the only way to its words.
#[derive(Debug)]
pub struct DispatchModule {
    pub(super) shader: CompiledShader,
    pub(super) accesses: Vec<MemoryAccess>,
    /// The texel loads of stored images that no store can meet (`masked_loads.rs`): not placed.
    pub(super) masked: Vec<ValueId>,
    pub(super) group_size: [u32; 3],
    pub(super) generation: Generation,
    /// What the module's stored images hold (`ShaderRegisters::texel_numbers`).
    pub(super) texel_numbers: Vec<(u32, TexelNumber)>,
    /// The formatted loads' V# shapes it was compiled for (`dispatch_fetched.rs`).
    pub(super) buffer_shapes: Vec<BufferShape>,
}

pub(super) use super::dispatch_threads::Threads;

pub(super) fn refuse<T>(reason: impl Into<String>) -> Result<T, Error> {
    Err(Error::Dispatch(reason.into()))
}

impl DispatchModule {
    pub(crate) fn new(
        shader: CompiledShader,
        accesses: Vec<MemoryAccess>,
        group_size: [u32; 3],
        generation: Generation,
    ) -> Self {
        let masked = super::masked_loads::proven(&shader.ir, &accesses);
        Self {
            shader,
            accesses,
            masked,
            group_size,
            generation,
            texel_numbers: Vec::new(),
            buffer_shapes: Vec::new(),
        }
    }

    /// The module as compiled for stored images holding `numbers`.
    pub(crate) fn with_texel_numbers(mut self, numbers: Vec<(u32, TexelNumber)>) -> Self {
        self.texel_numbers = numbers;
        self
    }

    /// The numbers its stored images were compiled to hold, by binding (floats if unlisted).
    pub fn texel_numbers(&self) -> &[(u32, TexelNumber)] {
        &self.texel_numbers
    }

    /// What the module loads and stores. No store's memory may overlap a load's, the
    /// module's tables, or what other work uses (`OtherWork`).
    pub fn accesses(&self) -> &[MemoryAccess] {
        &self.accesses
    }

    pub fn program(&self) -> &Program {
        &self.shader.ir
    }

    pub fn constants(&self) -> &[(ValueId, u32)] {
        &self.shader.constants
    }

    pub fn resources(&self) -> &ResourcePlan {
        &self.shader.resources
    }

    /// The module's words, for `spirv-val` only: a dispatch runs what `check` approves.
    pub fn words_to_validate(&self) -> &[u32] {
        &self.shader.spirv
    }

    /// The number of groups. A size in threads needs a module that compares each thread with
    /// its limits, and the other way round.
    pub(super) fn groups(&self, dispatch: &DispatchMemory<'_>) -> Result<[u32; 3], Error> {
        match (dispatch.size, self.shader.resources.thread_limits) {
            (DispatchSize::Groups(groups), None) => Ok(groups),
            (DispatchSize::Threads(threads), Some(_)) if dispatch.first_group == [0; 3] => {
                Ok([0, 1, 2].map(|axis| threads[axis].div_ceil(self.group_size[axis])))
            }
            (size, limits) => refuse(format!(
                "{size:?} from group {:?}, for a module whose thread limits are {limits:?}",
                dispatch.first_group
            )),
        }
    }

    fn threads(&self, dispatch: &DispatchMemory<'_>, groups: [u32; 3]) -> Result<Threads, Error> {
        let first = dispatch.first_group;
        let mut threads = Threads {
            counts: [0; AXES],
            largest: [0; AXES],
            group: self.group_size,
            limits: match dispatch.size {
                DispatchSize::Threads(limits) => Some(limits),
                DispatchSize::Groups(_) => None,
            },
        };
        let sizes = self.group_size.into_iter().map(|size| (0, size));
        let axes = sizes.chain(first.into_iter().zip(groups));
        for (axis, (first, count)) in axes.enumerate() {
            let last = count
                .checked_sub(1)
                .and_then(|last| first.checked_add(last));
            let Some(last) = last else {
                return refuse(format!("{groups:?} groups from {first}"));
            };
            threads.counts[axis] = count;
            threads.largest[axis] = last;
        }
        Ok(threads)
    }

    /// Checks one dispatch. `read` reads a dword of guest memory. Each address is read at
    /// most once, and the approval supplies what was read.
    pub fn check<'a>(
        &'a self,
        dispatch: &DispatchMemory<'a>,
        read: ReadDword<'_>,
    ) -> Result<CheckedDispatch<'a>, Error> {
        let others = dispatch.others.accesses()?;
        let groups = self.groups(dispatch)?;
        let threads = self.threads(dispatch, groups)?;
        let mut tables = BTreeMap::new();
        let mut once = |address| *tables.entry(address).or_insert_with(|| read(address));
        let mut values = DrawValues::new(
            &self.shader.ir,
            dispatch.user_data,
            &mut once,
            self.generation,
        );
        let fetched = self.fetched_for(dispatch, &mut values)?;
        let words = self.words(dispatch, &mut values, &fetched)?;
        let descriptors = Descriptors::read(self, dispatch, &mut values)?;
        let stores = self.places(dispatch, &descriptors, &mut values, &threads)?;
        drop(values);
        let tables: Vec<u64> = tables.into_keys().collect();
        self.check_overlaps(
            dispatch,
            &others,
            (&tables, &stores, &descriptors),
            threads.counts,
        )?;
        let unordered_stores = Self::check_stores(&stores, &threads, &descriptors)?;
        let raw = robust_used(&stores);
        let mut memory = Vec::new();
        let fetched_bindings = fetched.iter().map(|it| it.0);
        for binding in descriptors.memory_bindings().chain(fetched_bindings) {
            let range = dispatch.bound(binding)?;
            memory.push(super::BoundMemory { binding, range });
        }
        let inputs = DispatchInputs {
            spirv: &self.shader.spirv,
            resources: &self.shader.resources,
            first_group: dispatch.first_group,
            groups,
            user_data: dispatch.user_data.to_vec(),
            words,
            memory,
            buffers: descriptors.buffers,
            images: descriptors.images,
            samplers: descriptors.samplers,
            table_images: descriptors.tables,
            fetched,
            unordered_stores,
        };
        Ok(CheckedDispatch::new(inputs, dispatch.others, raw))
    }
}
