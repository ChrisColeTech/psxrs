//! Everything that touches the disk, other processes or the OS. The model decides; these read,
//! write, spawn and watch.
#[cfg(target_os = "macos")]
pub mod app_bundle;
pub mod artwork_decode;
pub mod artwork_store;
pub mod build_facts;
pub mod build_folder;
pub mod data_dir;
pub mod files;
pub mod font_files;
pub mod frame_record;
pub mod gpu_log;
pub mod jobs;
pub mod library_file;
pub mod library_ops;
pub mod pickers;
pub mod platform;
pub mod run;
pub mod shell_open;
pub mod source_card;
pub mod sources;
pub mod startup_log;
pub mod toolchain;

#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod services_tests;
#[cfg(test)]
mod sources_tests;
