use super::context::Context;
use super::state::State;
use crate::constants::PHYSICAL_DEVICE_INDEX;
use crate::model::{Error, ExecutionReport};

pub fn execute_compute(spirv: &[u32]) -> Result<ExecutionReport, Error> {
    let context = Context::create(PHYSICAL_DEVICE_INDEX)?;
    let mut state = State::create(&context)?;
    let descriptor = state.create_pipeline(spirv)?;
    let dispatch_time = state.dispatch(descriptor)?;
    let values = state.read_output()?;
    Ok(ExecutionReport {
        physical_device_index: PHYSICAL_DEVICE_INDEX,
        device_name: context.device_name()?,
        driver_version: context.properties.driver_version,
        dispatch_time,
        values,
    })
}
