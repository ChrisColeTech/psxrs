//! This host's video decoder: VideoToolbox on macOS, a refuse-by-name builder elsewhere. The
//! HLE that calls it is `crate::startup_videodec`.

#[cfg(target_os = "macos")]
#[path = "videodec_macos.rs"]
mod videodec_macos;
#[cfg(target_os = "macos")]
pub(crate) use videodec_macos::host;

#[cfg(not(target_os = "macos"))]
#[path = "videodec_gone.rs"]
mod videodec_gone;
#[cfg(not(target_os = "macos"))]
pub(crate) use videodec_gone::host;
