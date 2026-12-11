//! The C ABI to the Obj-C adapter: the exchanged structs (`media_macos_adapter.h`) and the entry
//! points, plus the small helpers for reading messages and naming errors.

use std::ffi::{c_char, c_int, c_void};

use crate::RegistryError;

/// The `kind` values the adapter reports.
pub(super) const VIDEO: c_int = 0;
pub(super) const AUDIO: c_int = 1;
/// Room for an adapter error message; every host message is short.
pub(super) const ERROR_BYTES: usize = 512;
pub(super) const HOST: &str = "host movie decoder";

/// The adapter's stream, in the layout of `psxrs_media_stream`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct StreamC {
    pub kind: c_int,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub pixel_aspect: f32,
    pub channels: u16,
    pub sample_rate: u32,
    pub duration_ms: u64,
    pub language: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct FrameC {
    pub width: u32,
    pub height: u32,
    pub timestamp_us: u64,
    pub full_range: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct BlockC {
    pub timestamp_us: u64,
    pub samples: u64,
}

unsafe extern "C" {
    pub(super) fn psxrs_media_open(
        bytes: *const u8,
        length: usize,
        unsupported: *mut c_int,
        error: *mut c_char,
        error_capacity: usize,
    ) -> *mut c_void;
    pub(super) fn psxrs_media_close(decoder: *mut c_void);
    pub(super) fn psxrs_media_streams(
        decoder: *mut c_void,
        streams: *mut StreamC,
        capacity: usize,
    ) -> c_int;
    pub(super) fn psxrs_media_select(
        decoder: *mut c_void,
        index: usize,
        error: *mut c_char,
        error_capacity: usize,
    ) -> c_int;
    pub(super) fn psxrs_media_video(
        decoder: *mut c_void,
        index: usize,
        desc: *mut FrameC,
        nv12: *mut *const u8,
        error: *mut c_char,
        error_capacity: usize,
    ) -> c_int;
    pub(super) fn psxrs_media_audio(
        decoder: *mut c_void,
        index: usize,
        desc: *mut BlockC,
        samples: *mut *const i16,
        error: *mut c_char,
        error_capacity: usize,
    ) -> c_int;
    pub(super) fn psxrs_media_rewind(
        decoder: *mut c_void,
        error: *mut c_char,
        error_capacity: usize,
    ) -> c_int;
}

pub(super) fn failed(call: &'static str, detail: String) -> RegistryError {
    RegistryError::new(HOST, call, detail)
}

/// The NUL-terminated text an adapter wrote into a buffer.
pub(super) fn message(buffer: &[c_char; ERROR_BYTES]) -> String {
    let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
    let raw: Vec<u8> = buffer[..end].iter().map(|b| *b as u8).collect();
    String::from_utf8_lossy(&raw).into_owned()
}
