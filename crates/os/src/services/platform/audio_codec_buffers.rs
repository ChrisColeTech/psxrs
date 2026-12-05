//! The buffers around the audio transforms: a packet into a sample, a filled sample's float
//! samples out, and the silent MPEG frame that primes the MP3 transform.

use windows::Win32::Media::MediaFoundation::{IMFSample, MFCreateMemoryBuffer, MFCreateSample};

/// A sample holding one buffer with `bytes`.
pub(super) fn sample_of(bytes: &[u8]) -> Result<IMFSample, String> {
    let length = u32::try_from(bytes.len().max(1)).map_err(|_| "a packet over 4 GiB")?;
    // SAFETY: the buffer is locked for exactly `length` bytes, which hold `bytes` (at most
    // `length` long) before it is unlocked; every interface is live.
    unsafe {
        let buffer = MFCreateMemoryBuffer(length).map_err(|error| error.message())?;
        let mut data = std::ptr::null_mut();
        buffer
            .Lock(&mut data, None, None)
            .map_err(|error| error.message())?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
        buffer.Unlock().map_err(|error| error.message())?;
        buffer
            .SetCurrentLength(bytes.len() as u32)
            .map_err(|error| error.message())?;
        let sample = MFCreateSample().map_err(|error| error.message())?;
        sample.AddBuffer(&buffer).map_err(|error| error.message())?;
        Ok(sample)
    }
}

/// Appends the 32-bit float samples a transform wrote into `sample`.
pub(super) fn read_floats(sample: Option<&IMFSample>, out: &mut Vec<f32>) -> Result<(), String> {
    let Some(sample) = sample else {
        return Err("an output with no sample".to_owned());
    };
    // SAFETY: the contiguous buffer is locked for `length` readable bytes until it is
    // unlocked below; nothing else holds it.
    unsafe {
        let buffer = sample
            .ConvertToContiguousBuffer()
            .map_err(|error| error.message())?;
        let mut data = std::ptr::null_mut();
        let mut length = 0;
        buffer
            .Lock(&mut data, None, Some(&mut length))
            .map_err(|error| error.message())?;
        let bytes = std::slice::from_raw_parts(data, length as usize);
        out.extend(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|word| f32::from_le_bytes(*word)),
        );
        buffer.Unlock().map_err(|error| error.message())?;
    }
    Ok(())
}

/// A frame of `frame`'s own header (no CRC, no padding) whose side information and data are
/// zero: every granule decodes to silence and the decoder's state stays as new.
pub(super) fn silent_frame(frame: &[u8]) -> Result<Vec<u8>, String> {
    let [first, second, third, fourth, ..] = *frame else {
        return Err(format!("an MPEG frame of {} bytes", frame.len()));
    };
    let padded = third & 0x2 != 0;
    // Layer I (bits 1-2 of the second byte are 3) pads with a 4-byte slot, II and III with 1.
    let slot = if (second >> 1) & 3 == 3 { 4 } else { 1 };
    let length = frame.len() - if padded { slot } else { 0 };
    let mut silent = vec![0; length.max(4)];
    silent[..4].copy_from_slice(&[first, second | 1, third & !0x2, fourth]);
    Ok(silent)
}
