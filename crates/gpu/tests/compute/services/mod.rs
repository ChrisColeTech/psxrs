//! gpu's own device context and resources, compiled into the compute tests. gpu's public API
//! can only dispatch one group with one buffer. The `unsafe` code stays in
//! `services/platform` (docs/00 section 2).

pub mod platform;
