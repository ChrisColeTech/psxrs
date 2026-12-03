//! Windows implementation of native backend probes.

mod abi;
pub(crate) mod execution;
mod execution_access;
#[cfg(test)]
mod execution_access_tests;
mod execution_active;
mod execution_arena;
mod execution_boundary;
mod execution_call_args;
mod execution_dynamic;
mod execution_fault;
mod execution_finish;
#[cfg(test)]
mod execution_finish_tests;
mod execution_graphics;
pub(crate) mod execution_guest_calls;
mod execution_guest_calls_stop;
#[cfg(test)]
mod execution_guest_calls_tests;
mod execution_imports;
mod execution_mapping;
mod execution_protect;
mod execution_raw;
pub(crate) mod execution_real;
pub(crate) mod execution_stop;
pub(crate) mod execution_thread_local;
mod execution_tls;
mod mapping;
mod memory;
mod red_zone;
mod tls;
mod veh;

use crate::{NativeProbeReport, ProbeError};

pub fn run() -> Result<NativeProbeReport, ProbeError> {
    let reservations = mapping::probe()?;
    let abi = abi::probe()?;
    let tls = tls::probe()?;
    let red_zone = red_zone::probe()?;
    let veh = veh::probe()?;
    Ok(NativeProbeReport {
        reservations,
        abi,
        tls,
        red_zone,
        veh,
    })
}
