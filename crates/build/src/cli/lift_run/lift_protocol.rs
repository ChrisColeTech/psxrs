//! The lift run's imports and faults (`closed`, `faults`, `imports`, `trace`, used by both
//! platforms' runs) and the Windows two-process run over the pipe protocol (`run` and the rest).

#[cfg(windows)]
mod called;
#[cfg(windows)]
mod channel;
pub(crate) mod closed;
#[cfg(windows)]
mod context;
pub(crate) mod faults;
#[cfg(windows)]
mod guest_access;
#[cfg(windows)]
mod guest_call;
#[cfg(windows)]
mod guest_device;
#[cfg(windows)]
mod image;
pub(crate) mod imports;
#[cfg(windows)]
mod progress;
#[cfg(windows)]
mod protect;
#[cfg(windows)]
mod run;
#[cfg(windows)]
mod sampler;
#[cfg(windows)]
mod serve;
#[cfg(windows)]
mod slot_hooks;
#[cfg(windows)]
mod slot_workers;
#[cfg(windows)]
mod stop_end;
pub(crate) mod trace;
#[cfg(windows)]
pub(crate) mod transit;
#[cfg(windows)]
mod workers;

#[cfg(windows)]
pub(super) use run::execute;

#[cfg(test)]
#[cfg(windows)]
#[path = "tests/lift_protocol.rs"]
mod tests;

#[cfg(test)]
#[cfg(windows)]
#[path = "tests/release_runner.rs"]
pub(crate) mod release_runner;
