use std::sync::Arc;

use super::context::Context;
use super::state::State;
use super::wave_run::{WaveDispatch, WaveRunner};
use crate::model::{Error, ExecutionReport};

/// Compiles a gfx7 compute program in the wave model and runs `groups` of it on the selected
/// device over the guest memory `sections` holds (the device tests' entry). `resources` is
/// `COMPUTE_PGM_RSRC2`.
pub fn execute_wave(
    binary: &shader::ShaderBinary,
    resources: u32,
    groups: [u32; 3],
    sections: &dyn os::sections::GuestSections,
) -> Result<(), Error> {
    let module = shader::compile_wave(binary, resources)
        .map_err(|error| Error::Shader(error.to_string()))?;
    let context = Arc::new(Context::create_selected()?);
    let mut runner = WaveRunner::create(Arc::clone(&context))?;
    let mut compute = super::Compute::create(context)?;
    let gds = match module.uses_gds {
        true => Some(compute.gds_buffer()?),
        false => None,
    };
    let run = WaveDispatch {
        key: 0,
        spirv: &module.spirv,
        invocations: module.invocations(),
        shared_bytes: module.shared_bytes,
        user: &binary.registers.user_sgprs,
        groups,
        gds,
    };
    runner.run(&run, sections)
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
