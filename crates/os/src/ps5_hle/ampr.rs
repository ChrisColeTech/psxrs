//! AMPR: the file ids (`apr.rs`), command buffers that read files and signal through memory and
//! counters (`commands.rs`), AMM's buffers that map partially resident ranges
//! (`amm_records.rs`) and its pool (`amm_pool.rs`), and their submission to two engines, APR's
//! and AMM's, that run them on host threads (`engine.rs`, `worker.rs`) with guest memory
//! reached as the GPU reaches it, and mapped through the backend's mapper.

mod amm;
mod amm_pool;
mod amm_ranges;
mod amm_records;
pub(crate) mod amm_resident;
pub(crate) mod amm_time;
mod buffer;
mod commands;
mod engine;
mod fetch;
mod lanes;
mod read_ahead;
pub(crate) mod read_order;
mod reads;
mod records;
mod sizes;
mod submit;
pub(crate) mod usage;
mod worker;

use std::sync::{Arc, Mutex};

use super::apr::{self, Ids};
use crate::{GuestAccess, GuestMapper, Registry, RegistryError, Vfs};

/// Registers the AMPR calls over the title's files, with guest memory and its mapper for the
/// engines. Call after the direct-memory family (GiveDirectMemory allocates through it).
pub(super) fn register(
    registry: &mut Registry,
    vfs: Vfs,
    (memory, mapper): (Arc<dyn GuestAccess>, Arc<dyn GuestMapper>),
) -> Result<(), RegistryError> {
    let ids = Ids::new(vfs);
    apr::register(registry, &ids)?;
    let buffers = buffer::Buffers::default();
    commands::register(registry, &buffers)?;
    amm_records::register(registry, &buffers)?;
    let lanes = lanes::Lanes::new(ids.clone());
    let (reader, counters) = (
        Arc::new(Mutex::new(reads::Reader::new(ids))),
        engine::counters(),
    );
    let pool = Arc::new(Mutex::new(amm_pool::Pool::default()));
    amm_resident::publish(&pool);
    let parts = |amm, lanes| engine::Parts {
        memory: Arc::clone(&memory),
        reader: Arc::clone(&reader),
        counters: Arc::clone(&counters),
        amm,
        lanes,
    };
    let apr = engine::Engine::new("ampr-apr", parts(None, Some(lanes)));
    submit::register(registry, &buffers, &apr)?;
    let amm_parts = engine::Amm {
        mapper,
        pool: Arc::clone(&pool),
    };
    let amm = engine::Engine::new("ampr-amm", parts(Some(amm_parts), None));
    amm::register(registry, &buffers, (&amm, &pool))
}
