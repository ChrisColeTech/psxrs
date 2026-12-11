//! The macOS video decoder: VideoToolbox decodes the raw H.264 access units through the Obj-C
//! adapter `videodec_macos.m`, which owns the session, the SPS/PPS and the copy into the
//! title's NV12 frame buffer. The host only carries the handle and the fields back.

use std::ffi::{c_int, c_void};
use std::sync::Arc;

use crate::RegistryError;
use crate::videodec::{Picture, VideoDecoder, VideoDecoderHost};

struct Host;

impl VideoDecoderHost for Host {
    fn create(&self, width: i32, height: i32) -> Result<Box<dyn VideoDecoder>, RegistryError> {
        // SAFETY: no pointers are borrowed; the adapter copies the two integers and returns an
        // owned handle or null.
        let handle = unsafe { psxrs_videodec_create(width, height) };
        if handle.is_null() {
            let reason = "the host could not create a VideoToolbox session";
            return Err(RegistryError::new("libSceVideodec", "decoder", reason));
        }
        Ok(Box::new(Decoder { handle }))
    }
}

pub(crate) fn host() -> Arc<dyn VideoDecoderHost> {
    Arc::new(Host)
}

/// One VideoToolbox session; its handle is owned here and freed on drop.
struct Decoder {
    handle: *mut c_void,
}

// SAFETY: the adapter is used from the guest thread that owns this decoder, and the handle is
// not shared: `VideoDecoder: Send` only moves it between threads, never shares it.
unsafe impl Send for Decoder {}

impl VideoDecoder for Decoder {
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError> {
        self.run(au, pts, attached, frame, false)
    }

    fn flush(&mut self, frame: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        self.run(&[], 0, 0, frame, true)
    }

    fn reset(&mut self) {
        // SAFETY: the handle is live until this decoder is dropped.
        unsafe { psxrs_videodec_reset(self.handle) };
    }
}

impl Decoder {
    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
        draining: bool,
    ) -> Result<Option<Picture>, RegistryError> {
        let (mut width, mut height, mut pitch, mut padded) = (0, 0, 0, 0);
        let (mut out_pts, mut out_attached, mut valid) = (0u64, 0u64, 0);
        // SAFETY: the handle is live; `au` and `frame` are this call's buffers; every out
        // pointer is a live local; the adapter copies at most `frame.len()` bytes.
        let code = unsafe {
            if draining {
                psxrs_videodec_flush(
                    self.handle,
                    frame.as_mut_ptr(),
                    frame.len(),
                    &mut width,
                    &mut height,
                    &mut pitch,
                    &mut padded,
                    &mut out_pts,
                    &mut out_attached,
                    &mut valid,
                )
            } else {
                psxrs_videodec_decode(
                    self.handle,
                    au.as_ptr(),
                    au.len(),
                    pts,
                    attached,
                    frame.as_mut_ptr(),
                    frame.len(),
                    &mut width,
                    &mut height,
                    &mut pitch,
                    &mut padded,
                    &mut out_pts,
                    &mut out_attached,
                    &mut valid,
                )
            }
        };
        if code < 0 {
            return Err(RegistryError::new(
                "libSceVideodec",
                "decode",
                "the host decoder failed",
            ));
        }
        if code != 0 || valid == 0 {
            return Ok(None);
        }
        Ok(Some(Picture {
            width: width as u32,
            height: height as u32,
            pitch: pitch as u32,
            padded_height: padded as u32,
            pts: out_pts,
            attached: out_attached,
        }))
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: the handle came from `psxrs_videodec_create` and is freed once, here.
        unsafe { psxrs_videodec_delete(self.handle) };
    }
}

unsafe extern "C" {
    fn psxrs_videodec_create(width: c_int, height: c_int) -> *mut c_void;
    #[allow(clippy::too_many_arguments)]
    fn psxrs_videodec_decode(
        handle: *mut c_void,
        au: *const u8,
        length: usize,
        pts: u64,
        attached: u64,
        frame: *mut u8,
        frame_cap: usize,
        out_width: *mut c_int,
        out_height: *mut c_int,
        out_pitch: *mut c_int,
        out_padded: *mut c_int,
        out_pts: *mut u64,
        out_attached: *mut u64,
        valid: *mut c_int,
    ) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn psxrs_videodec_flush(
        handle: *mut c_void,
        frame: *mut u8,
        frame_cap: usize,
        out_width: *mut c_int,
        out_height: *mut c_int,
        out_pitch: *mut c_int,
        out_padded: *mut c_int,
        out_pts: *mut u64,
        out_attached: *mut u64,
        valid: *mut c_int,
    ) -> c_int;
    fn psxrs_videodec_reset(handle: *mut c_void);
    fn psxrs_videodec_delete(handle: *mut c_void);
}
