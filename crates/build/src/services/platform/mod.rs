//! Windows calls the lift build needs: confining its compilers in a job object and reading how much
//! memory is free, and sampling the lifted guest's threads. Every `unsafe` block in the build
//! crate is here.

#[cfg(all(test, windows))]
mod cpu_time;
mod guest_process;
mod job;
mod memory;
mod slots;
mod thread_sample;
mod ticker;
#[cfg(windows)]
mod tracking;
#[cfg(all(test, windows))]
mod watched;

#[cfg(all(test, windows))]
pub(crate) use cpu_time::{family_cpu, resources};
pub use guest_process::ProcessMemory;
pub use job::confine_children;
pub use memory::available_bytes;
#[cfg(windows)]
pub use slots::{SlotRequest, Slots};
#[cfg(all(test, windows))]
pub(crate) use thread_sample::current_thread_id;
pub use thread_sample::ticks;
#[cfg(windows)]
pub use thread_sample::{SampledThread, threads_of};
#[cfg(windows)]
pub use ticker::Ticker;
#[cfg(windows)]
pub use tracking::TrackBlock;
#[cfg(all(test, windows))]
pub(crate) use watched::watched_pages;
