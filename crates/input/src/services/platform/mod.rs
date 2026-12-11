#[cfg(windows)]
pub mod hid_device;
#[cfg(windows)]
pub mod hid_discovery;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod xinput;
