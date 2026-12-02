//! Windows calls the lift build needs: confining its compilers in a job object and reading how much
//! memory is free. Every `unsafe` block in the build crate is here.

mod guest_process;
mod job;
mod memory;
#[cfg(all(test, windows))]
mod watched;

pub use guest_process::ProcessMemory;
pub use job::confine_children;
pub use memory::available_bytes;
#[cfg(all(test, windows))]
pub(crate) use watched::watched_pages;
