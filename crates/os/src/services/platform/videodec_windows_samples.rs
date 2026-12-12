//! The bytes into and out of the H.264 decoder's samples: an access unit into a new sample,
//! an empty sample for the decoder to fill, and a decoded NV12 picture into the title's frame
//! at the console's pitch and padded height.

use windows::Win32::Media::MediaFoundation::{IMFSample, MFCreateMemoryBuffer, MFCreateSample};

use super::super::media_types::{Shape, failed};
use crate::RegistryError;

/// A sample holding the access unit `au`, at sample time `time`.
pub(super) fn unit_sample(au: &[u8], time: i64) -> Result<IMFSample, RegistryError> {
    let length = u32::try_from(au.len())
        .map_err(|_| RegistryError::new("host video decoder", "input", "unit over 4 GiB"))?;
    let sample = empty_sample(length)?;
    // SAFETY: `sample` is a live interface holding the one buffer added above.
    let buffer = unsafe { sample.GetBufferByIndex(0) }
        .map_err(|error| failed("GetBufferByIndex", &error))?;
    let mut data = std::ptr::null_mut();
    // SAFETY: `data` is valid for writes; the buffer stays locked until Unlock.
    unsafe { buffer.Lock(&mut data, None, None) }
        .map_err(|error| failed("IMFMediaBuffer::Lock", &error))?;
    // SAFETY: while locked, `data` holds at least `length` writable bytes, and `au` does not
    // overlap the buffer's own memory.
    unsafe { std::ptr::copy_nonoverlapping(au.as_ptr(), data, au.len()) };
    // SAFETY: the buffer was locked above; the sample keeps its own reference to it.
    unsafe {
        buffer
            .Unlock()
            .map_err(|e| failed("IMFMediaBuffer::Unlock", &e))?;
        buffer
            .SetCurrentLength(length)
            .map_err(|e| failed("SetCurrentLength", &e))?;
        sample
            .SetSampleTime(time)
            .map_err(|e| failed("SetSampleTime", &e))?;
    }
    Ok(sample)
}

/// An empty sample of `bytes` for the decoder to fill.
pub(super) fn empty_sample(bytes: u32) -> Result<IMFSample, RegistryError> {
    // SAFETY: plain calls returning new, owned objects; the sample keeps the buffer.
    unsafe {
        let buffer = MFCreateMemoryBuffer(bytes).map_err(|e| failed("MFCreateMemoryBuffer", &e))?;
        let sample = MFCreateSample().map_err(|e| failed("MFCreateSample", &e))?;
        sample
            .AddBuffer(&buffer)
            .map_err(|e| failed("AddBuffer", &e))?;
        Ok(sample)
    }
}

/// The sample's NV12 picture into `frame` at `pitch`, the last luma and chroma rows repeated
/// down to the padded height (the columns past the width are left as they are).
pub(super) fn copy(
    sample: &IMFSample,
    shape: &Shape,
    pitch: usize,
    padded: usize,
    frame: &mut [u8],
) -> Result<(), RegistryError> {
    // SAFETY: `sample` is a live interface; the call returns a buffer it holds a reference to.
    let buffer = unsafe { sample.ConvertToContiguousBuffer() }
        .map_err(|error| failed("ConvertToContiguousBuffer", &error))?;
    let (mut data, mut length) = (std::ptr::null_mut(), 0u32);
    // SAFETY: `data` and `length` are valid for writes; the buffer stays locked until Unlock.
    unsafe { buffer.Lock(&mut data, None, Some(&mut length)) }
        .map_err(|error| failed("IMFMediaBuffer::Lock", &error))?;
    // SAFETY: while locked, `data` points to `length` readable bytes owned by the buffer.
    let bytes = unsafe { std::slice::from_raw_parts(data, length as usize) };
    let copied = place(bytes, shape, pitch, padded, frame);
    // SAFETY: the buffer was locked above and `bytes` is not used past this point.
    unsafe { buffer.Unlock() }.map_err(|error| failed("IMFMediaBuffer::Unlock", &error))?;
    copied
}

/// The planes of a decoded sample (rows of `stride`, `rows` luma rows before the chroma) into
/// the console's layout. An odd width's chroma row carries its last pair too.
fn place(
    bytes: &[u8],
    shape: &Shape,
    pitch: usize,
    padded: usize,
    frame: &mut [u8],
) -> Result<(), RegistryError> {
    let (stride, width, height) = (shape.stride, shape.width, shape.height);
    let (chroma, chroma_rows) = (stride * shape.rows, height.div_ceil(2));
    let chroma_width = (width + (width & 1)).min(pitch);
    let fits = chroma_width <= stride && pitch * padded * 3 / 2 <= frame.len();
    if height == 0 || !fits || bytes.len() < chroma + stride * (chroma_rows - 1) + chroma_width {
        let detail = format!("{} bytes for {shape:?}", bytes.len());
        return Err(RegistryError::new("host video decoder", "picture", detail));
    }
    let (luma_out, chroma_out) = frame.split_at_mut(pitch * padded);
    let planes = [
        (luma_out, 0, height, padded, width),
        (chroma_out, chroma, chroma_rows, padded / 2, chroma_width),
    ];
    for (plane, source, rows, total, wide) in planes {
        for row in 0..total {
            let from = source + row.min(rows - 1) * stride;
            plane[row * pitch..row * pitch + wide].copy_from_slice(&bytes[from..from + wide]);
        }
    }
    Ok(())
}
