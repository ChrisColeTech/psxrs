//! Windows calls the lift build needs: confining its compilers in a job object and reading how much
//! memory is free, and sampling the lifted guest's threads; on macOS, the single-process run's
//! loaded image (`lift_image`). Every `unsafe` block in the build crate is here.

#[cfg(test)]
#[cfg(windows)]
mod cpu_time;
#[cfg(windows)]
mod guest_process;
#[cfg(windows)]
mod guest_view;
#[cfg(not(windows))]
mod host_regions;
mod job;
#[cfg(not(windows))]
mod lift_image;
mod memory;
#[cfg(not(windows))]
mod page_guard;
#[cfg(windows)]
mod process_modules;
#[cfg(windows)]
mod slots;
#[cfg(windows)]
mod thread_sample;
#[cfg(windows)]
mod ticker;
#[cfg(windows)]
mod tracking;
#[cfg(windows)]
mod tracking_log;
#[cfg(not(windows))]
mod vulkan;
#[cfg(test)]
#[cfg(windows)]
mod watched;

#[cfg(all(test, windows))]
pub(crate) use cpu_time::{family_cpu, resources};
#[cfg(windows)]
pub use guest_process::ProcessMemory;
#[cfg(windows)]
pub use guest_view::GuestView;
#[cfg(not(windows))]
pub use host_regions::committed_runs;
pub use job::confine_children;
#[cfg(not(windows))]
pub(crate) use lift_image::{GuestHook, install_gfx, install_hook};
#[cfg(not(windows))]
pub use lift_image::{ImportCall, LiftImage};
pub use memory::available_bytes;
#[cfg(not(windows))]
pub use page_guard::Guard as PageGuard;
#[cfg(windows)]
pub use process_modules::modules_of;
#[cfg(all(test, windows))]
pub use slots::GuestAnswer;
#[cfg(windows)]
pub use slots::{SlotRequest, Slots};
#[cfg(all(test, windows))]
pub(crate) use thread_sample::current_thread_id;
#[cfg(windows)]
pub use thread_sample::ticks;
#[cfg(windows)]
pub use thread_sample::{SampledThread, threads_of};
#[cfg(windows)]
pub use ticker::Ticker;
#[cfg(windows)]
pub use tracking::TrackBlock;
#[cfg(windows)]
pub use tracking_log::LoggedView;
#[cfg(not(windows))]
pub use vulkan::driver as vulkan_driver;
#[cfg(target_os = "macos")]
pub use vulkan::select_packaged_vulkan;
#[cfg(all(test, windows))]
pub(crate) use watched::watched_pages;
