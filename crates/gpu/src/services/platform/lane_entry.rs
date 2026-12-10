//! The lane path's device entry (docs/waves/W1c.md): a gfx7 compute program compiled by
//! `shader::compile_lane` and run over guest memory kept as sections, as `execute_wave` runs
//! the wave model, so the device tests and the comparison harness run one dispatch both ways.

use std::sync::Arc;

use super::context::Context;
use super::{Compute, LaneMemory, RenderDevice};
use crate::model::Error;
use crate::services::renderer::compute_lane_run::{Lane, LaneRun, run_lane, uses_gds};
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
/// `guest`. A program or dispatch the lane path refuses is `Error::Unsupported`, prefixed
/// `the lane path refuses`.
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
    let mut memory = LaneMemory::create(Arc::clone(&context))?;
    let mut device = RenderDevice::create(&context)?;
    let mut compute = Compute::create(context)?;
    let mut cache = TexelCache::default();
    let mut binary = binary.clone();
    for _ in 0..2 {
        let module = shader::compile_lane(&binary).map_err(|error| refused(error.to_string()))?;
        let formats = binary.registers.untyped_formats.clone();
        let gds = match uses_gds(&module) {
            true => Some(compute.gds_buffer()?),
            false => None,
        };
        let run = LaneRun {
            module: &module,
            user: &binary.registers.user_sgprs,
            groups,
            gds,
            formats: &formats,
        };
        let parts = (&mut memory, &mut compute, &mut cache);
        match run_lane(parts, &run, (guest, sections), Some(&mut device))? {
            Lane::Ran {
                direct,
                copied,
                images,
            } => {
                return Ok(LaneBound {
                    direct,
                    copied,
                    images,
                    gpu: compute.take_gpu_time(),
                });
            }
            Lane::Again(wanted) => {
                binary.registers.texel_numbers = wanted.numbers;
                binary.registers.untyped_formats = wanted.formats;
            }
            Lane::Refused(text) => return Err(refused(text)),
        }
    }
    let text = "its texel numbers or formats changed after a second compile";
    Err(refused(text.into()))
}
