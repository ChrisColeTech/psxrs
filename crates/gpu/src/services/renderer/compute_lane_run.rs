//! One lane-path dispatch on the device (docs/waves/W1c.md §1, docs/waves/L1-GFX7.md H1-H4):
//! its inputs resolved by `DispatchModule::lane_inputs` with no dispatch proofs, then recorded
//! by the wave runner with the dispatches before it and not waited for
//! (`platform/wave_lane.rs`): its buffers bound in place in imported guest memory or copied by
//! the device, its images as the draws bind them (`compute_lane_images.rs`). The descriptors
//! are read by the CPU, as shadPS4 reads them; a read waits for the runs in flight only where
//! their writes may land (`platform/wave_flight.rs`). An image dispatch that stores to guest
//! memory is waited for, then written back. One that does not is submitted and not waited
//! for; its views stay alive until that run retires.

use std::time::Duration;

use ash::vk;
use os::GuestAccess;
use os::sections::GuestSections;
use shader::{DispatchMemory, DispatchModule, DispatchSize, OtherWork, Work};

use super::compute_lane_cut as cut;
use super::compute_lane_for::untyped_formats;
pub(crate) use super::compute_lane_for::{COMPILES, LaneFor, uses_gds};
use super::compute_lane_for::{degamma, image_tables, known_dwords, lane_ranges, lane_stores};
use super::compute_lane_images::{lane_images, texel_numbers, write_back};
use super::compute_lane_labels::land_reached;
use super::compute_store_orders::lane_orders;
use super::wave_texels::TexelCache;
use crate::model::Error;
use crate::services::platform::{LaneDispatch, RenderDevice, WaveRunner};

/// One dispatch of a lane module.
pub(crate) struct LaneRun<'a> {
    pub module: &'a DispatchModule,
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub user: &'a [u32],
    pub groups: [u32; 3],
    /// The guest's GDS, for a module that uses it; the group memory, for a cut one.
    pub gds: Option<vk::Buffer>,
    pub group: Option<vk::Buffer>,
    /// What the module was compiled for.
    pub compiled: &'a LaneFor,
}

/// How a lane dispatch went, when the device had no fault.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Lane {
    /// It ran: buffers bound in place, buffers copied, images; and the device's time when it
    /// was waited for.
    Ran {
        direct: u32,
        copied: u32,
        images: u32,
        gpu: Option<Duration>,
    },
    /// The module must be compiled for these first.
    Again(LaneFor),
    /// The lane path can't take this dispatch, and why: it goes to the wave model.
    Refused(String),
}

/// Resolve the descriptors that must agree before `lane_inputs` checks the module.
pub(super) fn descriptors(
    run: &LaneRun<'_>,
    guest: &dyn GuestAccess,
    read: &mut dyn FnMut(u64) -> Option<u32>,
) -> Result<(Vec<shader::BoundMemory>, Option<LaneFor>), String> {
    let module = run.module;
    let formats = untyped_formats(module, run.user, guest)?;
    // A planning module's images are 2D, which the dispatch's check would refuse: compiled
    // for the T#s first, then for their texel numbers.
    let tables = Some(image_tables(module, run.user, guest)?);
    // A formatted store through a V# in a table: compiled for the words found there.
    let reason = |e: shader::Error| e.to_string();
    let stores = module.store_formats(run.user, read).map_err(reason)?;
    let bindings = module.buffer_memory(run.user, read).map_err(reason)?;
    // Its constant loads proven in range (`known_dwords`): compiled for what is known.
    let lengths = known_dwords(module, &bindings);
    let held = run.compiled;
    let compiled = (&held.formats, &held.tables, &held.stores, &held.lengths);
    let again = ((&formats, &tables, &stores, &lengths) != compiled).then(|| LaneFor {
        formats,
        tables,
        stores,
        lengths,
        ..held.clone()
    });
    Ok((bindings, again))
}

/// Runs `run` over guest memory. A render `device` is needed only for a module with images.
pub(crate) fn run_lane(
    (runner, cache): (&mut WaveRunner, &mut TexelCache),
    run: &LaneRun<'_>,
    (guest, sections): (&dyn GuestAccess, &dyn GuestSections),
    device: Option<&mut RenderDevice>,
    before: super::live_reads::Before<'_>,
) -> Result<Lane, Error> {
    let module = run.module;
    let held = run.compiled;
    let mut read = |address: u64| {
        let mut bytes = [0; 4];
        guest.read(address, &mut bytes).ok()?;
        Some(u32::from_le_bytes(bytes))
    };
    let bindings = match descriptors(run, guest, &mut read) {
        Ok((_, Some(next))) => return Ok(Lane::Again(next)),
        Ok((bindings, None)) => bindings,
        Err(text) => return Ok(Lane::Refused(text)),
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
    let orders = lane_orders(module, &inputs, device.as_deref())?;
    // And for the samplers that force sRGB decoding (`degamma.rs`).
    let degamma = degamma(&inputs);
    if (&numbers, &orders, &degamma) != (&held.numbers, &held.orders, &held.degamma) {
        return Ok(Lane::Again(LaneFor {
            numbers,
            orders,
            degamma,
            ..held.clone()
        }));
    }
    let ranges = lane_ranges(module, &inputs);
    let gds = match module.resources().gds_binding(uses_gds(module)) {
        Some(binding) => {
            let missing = || Error::Driver("a GDS module with no GDS".into());
            Some((binding, run.gds.ok_or_else(missing)?))
        }
        None => None,
    };
    let stored = lane_stores(module, &ranges, gds.is_some());
    let plain = inputs.images.is_empty() && inputs.samplers.is_empty() && stored.is_some();
    land_reached((&ranges, plain), guest, runner)?;
    let lane = LaneDispatch {
        key: run.key,
        spirv: inputs.spirv,
        groups: inputs.groups,
        ranges: &ranges,
        words: (inputs.resources.words_binding).map(|it| (it, &inputs.words[..])),
        gds,
        group: None,
    };
    // Itself, or a cut module's two halves (`compute_lane_cut.rs`).
    let lanes = &cut::halves(lane, module, run.group)[..];
    let (ran, images) = match device {
        None if inputs.images.is_empty() && inputs.samplers.is_empty() => {
            let defer = !super::compute_lane_times::wanted();
            before(None)?; // By its stores alone measured no drop (FPS2-FL step 1).
            (cut::run(runner, lanes, sections, (&mut [], &[]), defer)?, 0)
        }
        None => {
            let text = "a lane-path program that reads images, with no render device to hold them";
            return Err(Error::Unsupported(text.into()));
        }
        Some(device) => {
            // Guest texel reads wait for a deferred dispatch that may write those bytes
            // (`WaveFlight::before_host` through `GuestAccess`). A stored image is waited
            // for below, before it is written back.
            let found = lane_images(module, &inputs, (guest, Some(&*device), cache))?;
            let defer = found.written.is_empty() && !super::compute_lane_times::wanted();
            let (ran, keep) =
                device.dispatch_kept(&found.images, &found.samplers, |images, samplers| {
                    cut::run(runner, lanes, sections, (images, samplers), defer)
                });
            if defer {
                runner.retain(keep);
            }
            let ran = ran?;
            for texture in found.written.iter().filter(|_| ran.is_ok()) {
                write_back(device, texture, guest)?;
            }
            (ran, found.images.len() as u32)
        }
    };
    Ok(match ran {
        Ok(ran) => Lane::Ran {
            direct: ran.direct,
            copied: ran.copied,
            images,
            gpu: ran.gpu,
        },
        Err(text) => Lane::Refused(text),
    })
}
