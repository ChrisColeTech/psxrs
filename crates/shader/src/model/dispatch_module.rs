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
use super::draw_values::{DrawValues, ReadDword};
use super::memory_access::MemoryAccess;
use super::thread_address::{AXES, ThreadAddress};
use super::{CompiledShader, Error, Generation, Program, ResourcePlan, ValueId};

/// A compute program's module and what it accesses. `check` is the only way to its words.
#[derive(Debug)]
pub struct DispatchModule {
    pub(super) shader: CompiledShader,
    pub(super) accesses: Vec<MemoryAccess>,
    pub(super) group_size: [u32; 3],
    pub(super) generation: Generation,
}

/// How many values each axis takes, and its largest one.
pub(super) struct Threads {
    pub counts: [u32; AXES],
    pub largest: [u32; AXES],
    /// The group's size, and for a size in threads, how many run on each axis.
    pub group: [u32; 3],
    pub limits: Option<[u32; 3]>,
}

impl Threads {
    /// The largest address of any thread that runs, when none wraps past 32 bits. In a size in
    /// threads, a thread's place on an axis (its group times the group's size, plus its
    /// number) is below the limit; when the address grows with that place, the bound is
    /// the place's, not each number's largest.
    pub fn last(&self, address: ThreadAddress) -> Option<u32> {
        let wide = address.last(self.largest)?;
        let Some(limits) = self.limits else {
            return Some(wide);
        };
        let mut last = u64::from(address.base);
        for axis in 0..AXES {
            let factor = u64::from(address.factors[axis]);
            if axis >= 3 {
                let own = u64::from(address.factors[axis - 3]) * u64::from(self.group[axis - 3]);
                if own == factor && limits[axis - 3] > 0 {
                    continue;
                }
                last += factor * u64::from(self.largest[axis]);
                continue;
            }
            let through_group = u64::from(self.group[axis]) * factor;
            let place = u64::from(address.factors[axis + 3]) == through_group;
            last += match place {
                true if limits[axis] > 0 => factor * u64::from(limits[axis] - 1),
                _ => factor * u64::from(self.largest[axis]),
            };
        }
        u32::try_from(last).ok().map(|last| last.min(wide))
    }
}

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
        Self {
            shader,
            accesses,
            group_size,
            generation,
        }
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

    /// The number of groups. A size in threads needs a module that compares each thread with
    /// its limits, and the other way round.
    fn groups(&self, dispatch: &DispatchMemory<'_>) -> Result<[u32; 3], Error> {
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

    /// The word block's contents.
    fn words(
        &self,
        dispatch: &DispatchMemory<'_>,
        values: &mut DrawValues<'_>,
    ) -> Result<Vec<u32>, Error> {
        let plan = &self.shader.resources;
        let mut words = vec![0; plan.words.len()];
        for word in &plan.words {
            let Some(slot) = words.get_mut(word.index as usize) else {
                return refuse(format!("word {} is outside the block", word.index));
            };
            *slot = values.at(&word.location)?;
        }
        if let (Some(first), DispatchSize::Threads(limits)) = (plan.thread_limits, dispatch.size) {
            if first as usize != words.len() {
                return refuse(format!("the thread limits are at word {first}"));
            }
            words.extend(limits);
        }
        Ok(words)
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
        let mut values = DrawValues::new(&self.shader.ir, dispatch.user_data, &mut once);
        let words = self.words(dispatch, &mut values)?;
        let descriptors = Descriptors::read(self, dispatch, &mut values)?;
        let stores = self.places(dispatch, &descriptors, &mut values, &threads)?;
        drop(values);
        let tables: Vec<u64> = tables.into_keys().collect();
        self.check_overlaps(dispatch, &others, &tables)?;
        Self::check_stores(&stores, &threads)?;
        let mut memory = Vec::new();
        for binding in descriptors.memory_bindings() {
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
        };
        Ok(CheckedDispatch::new(inputs, dispatch.others))
    }
}
