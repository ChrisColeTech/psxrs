//! The lane path's device entry (docs/waves/W1c.md): a gfx7 compute program compiled by
//! `shader::compile_lane` and run over guest memory kept as sections, as `execute_wave` runs
//! the wave model, so the device tests and the comparison harness run one dispatch both ways.

use std::sync::Arc;

use super::context::Context;
use super::{Compute, RenderDevice, WaveRunner};
use crate::model::Error;
use crate::services::renderer::compute_lane_run::{
    COMPILES, Lane, LaneFor, LaneRun, run_lane, uses_gds,
};
use crate::services::renderer::wave_texels::TexelCache;

/// What one lane dispatch bound: buffers in place, buffers copied, and images; and the
/// device's time for the dispatch, where its queue writes timestamps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaneBound {
    pub direct: u32,
    pub copied: u32,
    pub images: u32,
    pub gpu: Option<std::time::Duration>,
}

/// Compiles `binary` for the lane path and runs `groups` of it on the selected device over
/// `guest`, waiting for it. A program or dispatch the lane path refuses is
/// `Error::Unsupported`, prefixed `the lane path refuses`.
pub fn execute_lane(
    binary: &shader::ShaderBinary,
    groups: [u32; 3],
    guest: &dyn os::GuestAccess,
) -> Result<LaneBound, Error> {
    let refused = |text: String| Error::Unsupported(format!("the lane path refuses: {text}"));
    let sections = guest
        .sections()
        .ok_or_else(|| Error::Request("the lane path needs guest memory as sections".into()))?;
    let context = Arc::new(Context::create_selected()?);
    // Compiled for this device's rounding, as the renderer's dispatch is.
    let mut binary = binary.clone();
    binary.registers.rounds_each_operation = context.rounds_each_operation;
    binary.registers.doubles = context.supported.doubles;
    let binary = &binary;
    let flight = Arc::new(super::WaveFlight::default());
    let mut runner = WaveRunner::create(Arc::clone(&context), None, flight)?;
    let mut device = RenderDevice::create(&context)?;
    let mut compute = Compute::create(context)?;
    let mut cache = TexelCache::default();
    let mut wanted = LaneFor::default();
    // Each pass's module is its own, and so is its pipeline's key.
    for pass in 0..COMPILES as u64 {
        let module = match shader::compile_lane(&wanted.binary(binary)) {
            Ok(module) => module,
            // A planning compile its 2D images refuse: compiled for no T# assumed instead.
            Err(_) if wanted.tables.is_none() => {
                wanted = wanted.unassumed();
                continue;
            }
            Err(error) => return Err(refused(error.to_string())),
        };
        let gds = match uses_gds(&module) {
            true => Some(compute.gds_buffer()?),
            false => None,
        };
        let cut = crate::services::renderer::compute_lane_cut::wanted(&module, groups);
        // What the bench runs (`diag_hot_pair.rs`): the halves' bytes, or why it is whole.
        let made = module
            .cut()
            .map(|it| (it.bytes(groups), it.dwords, it.carried));
        println!("lane cut {pass}: {made:?} (bytes, shared dwords, carried values)");
        if let Ok(cut) = module.cut() {
            use crate::services::renderer::shader_dump::dump;
            let words = module.words_to_validate();
            dump(pass, "bench-lane", words);
            dump(pass, "bench-lane-first", &cut.first);
            dump(pass, "bench-lane-second", &cut.second);
        }
        let group = cut
            .map(|cut| compute.group_memory(cut.bytes(groups)))
            .transpose()?;
        let run = LaneRun {
            module: &module,
            key: pass,
            user: &binary.registers.user_sgprs,
            groups,
            gds,
            group,
            compiled: &wanted,
        };
        let (parts, device) = ((&mut runner, &mut cache), Some(&mut device));
        // No draw is queued here: nothing goes before it.
        match run_lane(parts, &run, (guest, sections), device, &mut |_| Ok(()))? {
            Lane::Ran {
                direct,
                copied,
                images,
                gpu,
            } => {
                let settled = runner.settle()?;
                return Ok(LaneBound {
                    direct,
                    copied,
                    images,
                    gpu: gpu.or(settled),
                });
            }
            Lane::Again(found) => wanted = found,
            Lane::Refused(text) => return Err(refused(text)),
        }
    }
    let text = "its descriptors changed after the last compile";
    Err(refused(text.into()))
}
