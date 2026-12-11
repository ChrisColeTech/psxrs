use std::sync::Arc;

use super::context::Context;
use super::state::State;
use super::wave_run::WaveRunner;
use crate::model::{Error, ExecutionReport};
use crate::services::renderer::compute_wave::texel_numbers;
use crate::services::renderer::compute_wave_images::{WaveRun, run_wave};
use crate::services::renderer::wave_texels::TexelCache;

/// Compiles a gfx7 compute program in the wave model and runs `groups` of it on the selected
/// device over guest memory kept as sections (the device tests' entry), binding the images it
/// reads as a GNM dispatch does. `resources` is `COMPUTE_PGM_RSRC2`.
pub fn execute_wave(
    binary: &shader::ShaderBinary,
    resources: u32,
    groups: [u32; 3],
    guest: &dyn os::GuestAccess,
) -> Result<(), Error> {
    let context = Arc::new(Context::create_selected()?);
    // Compiled for this device's rounding, as the renderer's dispatch is.
    let mut binary = binary.clone();
    binary.registers.rounds_each_operation = context.rounds_each_operation;
    let binary = &binary;
    let compile = |binary: &shader::ShaderBinary| {
        shader::compile_wave(binary, resources).map_err(|error| Error::Shader(error.to_string()))
    };
    let mut module = compile(binary)?;
    // Compiled again for its images' texel numbers and shapes, as the renderer's dispatch is.
    let user = &binary.registers.user_sgprs;
    let (numbers, shapes) = texel_numbers(&module, user, guest)?;
    if !numbers.is_empty() || !shapes.is_empty() {
        let mut binary = binary.clone();
        (
            binary.registers.texel_numbers,
            binary.registers.image_shapes,
        ) = (numbers, shapes);
        module = compile(&binary)?;
    }
    let sections = guest
        .sections()
        .ok_or_else(|| Error::Request("the wave model needs guest memory as sections".into()))?;
    let flight = Arc::new(super::WaveFlight::default());
    let mut runner = WaveRunner::create(Arc::clone(&context), None, flight)?;
    let mut device = super::RenderDevice::create(&context)?;
    let mut compute = super::Compute::create(context)?;
    let gds = match module.uses_gds {
        true => Some(compute.gds_buffer()?),
        false => None,
    };
    let run = WaveRun {
        module: &module,
        key: 0,
        user: &binary.registers.user_sgprs,
        groups,
        gds,
        writes: None,
    };
    let mut texels = TexelCache::default();
    let runners = (&mut runner, &mut texels);
    run_wave(runners, &run, (guest, sections), Some(&mut device))?;
    // A dispatch without images may be put off (`wave_stream.rs`): it has run once this returns.
    runner.settle().map(|_| ())
}

pub fn execute_compute(spirv: &[u32]) -> Result<ExecutionReport, Error> {
    let index = super::device_order::selected_index()?;
    let context = Context::create(index)?;
    let mut state = State::create(&context)?;
    let descriptor = state.create_pipeline(spirv)?;
    let dispatch_time = state.dispatch(descriptor)?;
    let values = state.read_output()?;
    Ok(ExecutionReport {
        physical_device_index: index,
        device_name: context.device_name()?,
        driver_version: context.properties.driver_version,
        dispatch_time,
        values,
    })
}
