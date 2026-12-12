//! A vertex program's formatted loads, which are how it fetches its vertices. What each one
//! reads is worked out for the draw, and the program is compiled for it
//! (docs/waves/RDNA.md, "What a draw must supply").
//!
//! **The bases:** Vulkan's vertex offset holds only what the hardware adds before the program
//! starts (the index offset register), and its first instance is 0. A first vertex or instance
//! that the program adds itself is in its user words, and the plan counts it. So neither is
//! added twice.

use std::ops::RangeInclusive;

use ash::vk;
use os::GuestAccess;
use shader::{FetchedBuffer, FetchedWord, ResourcePlan, ShaderBinary};

use super::refuse;
use crate::model::Error;
use crate::services::gfx10_times::{self, Part};
use crate::services::renderer::request::Bound;
use crate::services::renderer::stages::read;

/// The values that `VertexIndex` and `InstanceIndex` take in the draw, both ends included.
pub(super) struct Indices {
    vertices: RangeInclusive<u32>,
    instances: RangeInclusive<u32>,
}

impl Indices {
    /// From the index buffer, or `count` generated indices. `offset` is added to each.
    pub fn new(
        (buffer, count): (Option<&(Vec<u8>, vk::IndexType)>, u32),
        offset: i32,
        instances: u32,
    ) -> Result<Self, Error> {
        let (least, most) = match buffer {
            Some((bytes, kind)) => {
                let size = if *kind == vk::IndexType::UINT32 { 4 } else { 2 };
                let index = |bytes: &[u8]| {
                    let place = bytes.iter().rev();
                    place.fold(0u32, |value, byte| value << 8 | u32::from(*byte))
                };
                let indices = || bytes.chunks_exact(size).map(index);
                (indices().min(), indices().max())
            }
            None => (Some(0), count.checked_sub(1)),
        };
        let (Some(least), Some(most)) = (least, most) else {
            return refuse("a draw of no vertices");
        };
        let add = |index: u32| u32::try_from(i64::from(index) + i64::from(offset)).ok();
        let (Some(first), Some(last)) = (add(least), add(most)) else {
            return refuse(format!(
                "vertex indices from {least} to {most}, plus {offset}"
            ));
        };
        Ok(Self {
            vertices: first..=last,
            instances: 0..=instances.saturating_sub(1),
        })
    }
}

/// Works out each load of the program for this draw, and gives the program their shapes.
pub(super) fn plan(
    binary: &mut ShaderBinary,
    (memory, modules): (&dyn GuestAccess, &super::modules::Modules),
) -> Result<Vec<FetchedBuffer>, Error> {
    let failed = |error: shader::Error| Error::Shader(format!("the vertex fetch: {error}"));
    let plan = gfx10_times::timed(Part::FetchDecode, || modules.fetch_plan(binary));
    let plan = plan.map_err(failed)?;
    // The plan only knows that a word couldn't be read, not why.
    let mut reason = None;
    let mut word = |address: u64| {
        let mut bytes = [0; 4];
        match memory.read(address, &mut bytes) {
            Ok(()) => Some(u32::from_le_bytes(bytes)),
            Err(error) => {
                reason.get_or_insert(error);
                None
            }
        }
    };
    let loads = plan.evaluate(&binary.registers.user_sgprs, &mut word);
    if let Some(reason) = reason {
        return Err(Error::Guest(format!("the vertex fetch: {reason}")));
    }
    let loads = loads.map_err(failed)?;
    binary.registers.buffer_shapes = loads.iter().map(|load| load.shape).collect();
    Ok(loads)
}

/// Each load's memory, with its words in the word block. Only the bytes the load can reach
/// are read. They are copied into an aligned place of their own, so a binding starts exactly
/// at its V#'s address, with nothing before it.
pub(super) fn bind(
    plan: &ResourcePlan,
    loads: &[FetchedBuffer],
    indices: &Indices,
    block: &mut [u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<(u32, Bound)>, Error> {
    let failed = |error: shader::Error| Error::Shader(format!("the vertex fetch: {error}"));
    let outside = || Error::Request("a formatted load outside its plan".to_owned());
    let mut bound = Vec::new();
    for planned in &plan.fetched {
        let load = loads.get(planned.load as usize).ok_or_else(outside)?;
        let reach = load.reach(&indices.vertices, &indices.instances);
        let reach = reach.map_err(failed)?;
        let mut bytes = match reach {
            0 => Vec::new(),
            reach => {
                let read_all = || read(memory, load.address(), u64::from(reach));
                gfx10_times::read(Part::FetchReads, u64::from(reach), read_all)?
            }
        };
        // The rest of the last dword is there, and the program doesn't use it.
        bytes.resize(FetchedBuffer::binding_bytes(0, reach) as usize, 0);
        bound.push((planned.binding, Bound::Storage(bytes.into())));
        let first = planned.first_word as usize;
        let slots = block.get_mut(first..first + FetchedWord::COUNT);
        let words = load.words(0).map_err(failed)?;
        slots.ok_or_else(outside)?.copy_from_slice(&words);
    }
    Ok(bound)
}
