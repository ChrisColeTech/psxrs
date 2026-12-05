//! AMPR's APR half: the file ids (`apr.rs`), command buffers that read files and signal through
//! memory and counters (`commands.rs`), and their submission to an engine that runs them on a
//! host thread (`engine.rs`, `worker.rs`) with guest memory reached as the GPU reaches it.

mod buffer;
mod commands;
mod engine;
mod reads;
mod records;
mod sizes;
mod submit;
mod worker;

use std::sync::Arc;

use super::apr::{self, Ids};
use crate::{GuestAccess, Registry, RegistryError, Vfs};

/// Registers the APR calls over the title's files, with guest memory for the engine.
pub(super) fn register(
    registry: &mut Registry,
    vfs: Vfs,
    memory: Arc<dyn GuestAccess>,
) -> Result<(), RegistryError> {
    let ids = Ids::new(vfs);
    apr::register(registry, &ids)?;
    let buffers = buffer::Buffers::default();
    commands::register(registry, &buffers)?;
    let engine = engine::Engine::new(memory, reads::Reader::new(ids));
    submit::register(registry, &buffers, &engine)
}
