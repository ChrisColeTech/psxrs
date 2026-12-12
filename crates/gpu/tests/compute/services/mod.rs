//! gpu's own device context and resources, compiled into the compute tests. gpu's public API
//! can only dispatch one group with one buffer. The `unsafe` code stays in
//! `services/platform` (docs/00 section 2).

// The command buffer keeps its times as a `Timing`; nothing here counts them.
#[allow(dead_code)]
#[path = "../../../src/services/batch_times.rs"]
pub mod batch_times;
#[path = "../../../src/services/completion.rs"]
pub mod completion;
#[allow(dead_code)]
#[path = "../../../src/services/flushes.rs"]
pub mod flushes;
#[allow(dead_code)]
#[path = "../../../src/services/gpu_gaps.rs"]
pub mod gpu_gaps;
#[allow(dead_code)]
#[path = "../../../src/services/host_imports.rs"]
pub mod host_imports;
#[allow(dead_code)]
#[path = "../../../src/services/kept.rs"]
pub mod kept;
pub mod platform;
