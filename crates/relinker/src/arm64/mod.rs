//! arm64 lowering for the native backend (offline x86-64 -> arm64). The B-0 probe's reference is
//! Lane A's lifted C for the same bytes (`tests/arm64_probe.rs`), not a recorded x86 run.

pub mod emit;

pub use emit::translate;
