//! The macOS movie decoder: AVFoundation's `AVAssetReader` demuxes the file's bytes and
//! `VTDecompressionSession` decodes H.264 to full-range NV12 while AVFoundation decodes AAC to
//! 16-bit PCM, behind the Obj-C adapter built by `build.rs`. A container or codec the host does
//! not read is refused by name (`OpenError::Unsupported`).

mod decoder;
mod ffi;

pub(crate) use decoder::host;

#[cfg(test)]
#[path = "tests/media_macos.rs"]
mod tests;
