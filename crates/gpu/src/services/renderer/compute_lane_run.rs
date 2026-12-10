//! One lane-path dispatch on the device (docs/waves/W1c.md §1): its inputs resolved by
//! `DispatchModule::lane_inputs` with no dispatch proofs, its buffers bound in place in
//! imported guest memory (`platform/lane_buffers.rs`), its images as the draws bind them
//! (`compute_lane_images.rs`), run once and waited for; copied stored ranges and stored images
//! are then written back to guest memory.

use ash::vk;
use os::GuestAccess;
use os::sections::GuestSections;
use shader::{DispatchMemory, DispatchModule, DispatchSize, Operation, OtherWork, Work};

pub(crate) use super::compute_lane_for::{COMPILES, LaneFor};
use super::compute_lane_for::{image_tables, untyped_formats};
use super::compute_lane_images::{lane_images, texel_numbers, write_back};
use super::wave_texels::TexelCache;
use crate::model::Error;
use crate::services::platform::{Binding, Compute, DispatchRun, Kind, LaneMemory, RenderDevice};

/// One dispatch of a lane module.
pub(crate) struct LaneRun<'a> {
    pub module: &'a DispatchModule,
    pub user: &'a [u32],
    pub groups: [u32; 3],
    /// The guest's GDS, for a module that uses it.
    pub gds: Option<vk::Buffer>,
    /// What the module was compiled for.
    pub compiled: &'a LaneFor,
}

/// How a lane dispatch went, when the device had no fault.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Lane {
    /// It ran: buffers bound in place, buffers copied, images.
    Ran {
        direct: u32,
        copied: u32,
        images: u32,
    },
    /// The module must be compiled for these first.
    Again(LaneFor),
    /// The lane path can't take this dispatch, and why: it goes to the wave model.
    Refused(String),
}

/// Whether the module uses the Global Data Share.
pub(crate) fn uses_gds(module: &DispatchModule) -> bool {
    let block = module.program().block.iter();
    block
        .clone()
        .any(|op| matches!(op, Operation::Shared { gds: true, .. }))
}

/// Runs `run` over guest memory. A render `device` is needed only for a module with images.
pub(crate) fn run_lane(
    (memory, compute, cache): (&mut LaneMemory, &mut Compute, &mut TexelCache),
    run: &LaneRun<'_>,
    (guest, sections): (&dyn GuestAccess, &dyn GuestSections),
    device: Option<&mut RenderDevice>,
) -> Result<Lane, Error> {
    let module = run.module;
    let formats = match untyped_formats(module, run.user, guest) {
        Ok(formats) => formats,
        Err(text) => return Ok(Lane::Refused(text)),
    };
    // A planning module's images are 2D, which the dispatch's check would refuse: compiled
    // for the T#s first, then for their texel numbers.
    let tables = match image_tables(module, run.user, guest) {
        Ok(tables) => Some(tables),
        Err(text) => return Ok(Lane::Refused(text)),
    };
    let mut read = |address: u64| {
        let mut bytes = [0; 4];
        guest.read(address, &mut bytes).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    // A formatted store through a V# in a table: compiled for the words found there.
    let stores = match module.store_formats(run.user, &mut read) {
        Ok(stores) => stores,
        Err(error) => return Ok(Lane::Refused(error.to_string())),
    };
    let compiled = (
        &run.compiled.formats,
        &run.compiled.tables,
        &run.compiled.stores,
    );
    if (&formats, &tables, &stores) != compiled {
        let numbers = run.compiled.numbers.clone();
        return Ok(Lane::Again(LaneFor {
            numbers,
            formats,
            tables,
            stores,
        }));
    }
    let bindings = match module.buffer_memory(run.user, &mut read) {
        Ok(bindings) => bindings,
        Err(error) => return Ok(Lane::Refused(error.to_string())),
    };
    let others = OtherWork {
        same_queue: Work::Known(Vec::new()),
        other_queues: Work::Known(Vec::new()),
        gpu_copies: Work::Known(Vec::new()),
        cpu: Work::Known(Vec::new()),
    };
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups(run.groups),
        user_data: run.user,
        bindings: &bindings,
        others: &others,
    };
    let inputs = match module.lane_inputs(&dispatch, &mut read) {
        Ok(inputs) => inputs,
        Err(error) => return Ok(Lane::Refused(error.to_string())),
    };
    let numbers = texel_numbers(module, &inputs);
    if numbers != run.compiled.numbers {
        return Ok(Lane::Again(LaneFor {
            numbers,
            formats,
            tables,
            stores,
        }));
    }
    let accesses = module.accesses().iter();
    let stored: Vec<u32> = accesses
        .filter(|it| it.stores)
        .map(|it| it.binding)
        .collect();
    let mut buffers = memory.buffers(&inputs, &stored, (guest, sections))?;
    if let Some(binding) = module.resources().gds_binding(uses_gds(module)) {
        let gds = run
            .gds
            .ok_or_else(|| Error::Driver("a GDS module with no GDS".into()))?;
        buffers.bindings.push(Binding {
            binding,
            kind: Kind::Kept(gds),
            memory: 0,
            offset: 0,
            bytes: crate::constants::GDS_BYTES,
        });
    }
    let (spirv, groups) = (inputs.spirv, inputs.groups);
    let both = (&buffers.bindings[..], &buffers.memories[..]);
    let (after, images) = match device {
        None if inputs.images.is_empty() && inputs.samplers.is_empty() => (
            compute.run_images(spirv, both, (&mut [], &[], &[]), groups)?,
            0,
        ),
        None => {
            let text = "a lane-path program that reads images, with no render device to hold them";
            return Err(Error::Unsupported(text.into()));
        }
        Some(device) => {
            let found = lane_images(module, &inputs, (guest, Some(&*device), cache))?;
            let run = DispatchRun {
                spirv,
                bindings: both.0,
                memories: both.1,
                groups,
                samplers: &found.samplers,
                arrays: &[],
            };
            let after = device.dispatch(compute, run, &found.images)?;
            for texture in &found.written {
                write_back(device, texture, guest)?;
            }
            (after, found.images.len() as u32)
        }
    };
    buffers.write_back(&after, guest)?;
    Ok(Lane::Ran {
        direct: buffers.direct,
        copied: buffers.copied,
        images,
    })
}
