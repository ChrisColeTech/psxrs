//! This host's video decoder: VideoToolbox on macOS, Media Foundation on Windows, a
//! refuse-by-name builder elsewhere. The HLE that calls it is `crate::startup_videodec`.

#[cfg(target_os = "macos")]
#[path = "videodec_macos.rs"]
mod videodec_macos;
#[cfg(target_os = "macos")]
pub(crate) use videodec_macos::host;

#[cfg(windows)]
#[path = "videodec_windows.rs"]
mod videodec_windows;
#[cfg(windows)]
#[path = "videodec_windows_mft.rs"]
mod videodec_windows_mft;
#[cfg(windows)]
#[path = "videodec_windows_samples.rs"]
mod videodec_windows_samples;
#[cfg(windows)]
pub(crate) use videodec_windows::host;

#[cfg(not(any(windows, target_os = "macos")))]
#[path = "videodec_gone.rs"]
mod videodec_gone;
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) use videodec_gone::host;
