//! gpu's own device layer, compiled into a test. It draws with any two modules, which gpu's
//! public API does not offer, and its `unsafe` stays in `services/platform` (docs/00 section
//! 2). Only the files the device layer needs are listed. When it starts to use another module
//! of `src/services`, that module's line goes here.

#[path = "../../src/services/batch_times.rs"]
pub mod batch_times;
#[path = "../../src/services/completion.rs"]
pub mod completion;
#[path = "../../src/services/draw_buffers.rs"]
pub mod draw_buffers;
#[path = "../../src/services/flushes.rs"]
pub mod flushes;
#[allow(dead_code)]
#[path = "../../src/services/gpu_gaps.rs"]
pub mod gpu_gaps;
#[path = "../../src/services/host_imports.rs"]
pub mod host_imports;
#[path = "../../src/services/kept.rs"]
pub mod kept;
#[path = "../../src/services/measured/mod.rs"]
pub mod measured;
#[path = "../../src/services/module_store.rs"]
pub mod module_store;
#[path = "../../src/services/new_targets.rs"]
pub mod new_targets;
#[path = "../../src/services/phases.rs"]
pub mod phases;
pub mod platform;
pub mod renderer;
#[path = "../../src/services/single_flight.rs"]
pub mod single_flight;
#[path = "../../src/services/stream_copies.rs"]
pub mod stream_copies;
#[path = "../../src/services/worker_pool.rs"]
pub mod worker_pool;
