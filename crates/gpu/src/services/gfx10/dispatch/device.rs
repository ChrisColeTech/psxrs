//! A checked dispatch on the device: each binding's guest memory is copied in, the dispatch
//! runs and is waited for, and the dwords it changed in a binding it stores to are written
//! back to guest memory. Memory inside a render target is refused (`Checked`). The mechanics
//! are shared (`platform/compute_buffers.rs`); the refusal names this program.

use os::GuestAccess;
use shader::DispatchInputs;

use super::program::refused;
use crate::model::Error;

/// Runs the checked inputs with `execute`, which is given the buffers and their memories and
/// answers the memories after. `stored` are the bindings the module stores to. Answers how
/// many dwords it changed.
pub(super) fn run(
    execute: impl FnOnce(
        &[crate::services::platform::Binding],
        &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, Error>,
    memory: &dyn GuestAccess,
    inputs: &DispatchInputs<'_>,
    stored: &[u32],
) -> Result<usize, Error> {
    crate::services::platform::run_compute_buffers(execute, memory, inputs, stored, &[], |reason| {
        refused(&reason)
    })
}
