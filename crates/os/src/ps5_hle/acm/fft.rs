//! `sceAcm_FFT(batch, size, count, input format, inputs[], output format, outputs[], flags)`:
//! a job of `count` forward transforms of `size` points.
//!
//! What GTA VI shows (its one call, `0x1427378fe`, the impulse-response loader at
//! `0x142737570`): flags 1, input format 0, `size` twice its block; the inputs are `size / 2`
//! floats apart in a buffer cleared first, the response's 16-bit samples over 32767 times a
//! gain, nothing scaled for the transform; the outputs become a reverb filter's blocks. So a
//! real transform (flag 1) reads `size / 2` floats (format 0) and zero-fills the rest, which
//! is also what AnyPS5's record says (half the input blocks for a real forward transform), and
//! the reverb's convolution must come out unscaled (`dsp`). Flag 8 drops the job's header;
//! flags 2 and 4 (inputs, outputs in pairs), complex transforms and 16-bit input are not used
//! by the title and stop by name.
//!
//! reference-matched: AnyPS5 `Export.cpp` `EncodeTransforms` (the checks, their order and
//! codes; a 16-byte header and, a transform, a 16-byte input record, 24 bytes of commands and a
//! 16-byte output record; 128-byte aligned buffers).

use super::guest::{self, Info};
use super::run::{Fft, Job};
use super::{ALIGNMENT, Acm, BAD_POINTER, BATCH_FULL, arg};
use crate::{Args, RegistryError};

const NAME: &str = "sceAcm_FFT";
const HEADER: u64 = 16;
const INPUT_RECORD: u64 = 16 + 24;
const OUTPUT_RECORD: u64 = 16;
const REAL: u64 = 1;
const NO_HEADER: u64 = 8;
pub(super) const SIZES: [u64; 4] = [256, 512, 1024, 2048];

/// Accounts a forward real job of `pairs` at the end of `info`: the record's offset and the
/// job, or the code. The pairs' pointers are checked as the console's library does.
pub(super) fn records(
    info: &mut Info,
    n: usize,
    format: u32,
    pairs: Vec<(u64, u64)>,
) -> Result<(u64, Job), u64> {
    let start = info.offset;
    let room = |end: u64| end <= info.size;
    let mut end = start.checked_add(HEADER).ok_or(BATCH_FULL)?;
    if !room(end) {
        return Err(BATCH_FULL);
    }
    for (input, output) in &pairs {
        if *input == 0 {
            return Err(BAD_POINTER);
        }
        if (input | output) & 127 != 0 {
            return Err(ALIGNMENT);
        }
        end += INPUT_RECORD + OUTPUT_RECORD;
        if !room(end) {
            return Err(BATCH_FULL);
        }
    }
    info.offset = end;
    Ok((start, Job::Fft(Fft { n, format, pairs })))
}

/// Writes the records `[from, info.offset)` (zeroed) and the info block back.
pub(super) fn commit(args: &dyn Args, at: u64, from: u64, info: Info) -> bool {
    let cleared = vec![0; (info.offset - from) as usize];
    args.write_memory(info.buffer + from, &cleared).is_ok() && guest::write_info(args, at, info)
}

impl Acm {
    pub(super) fn fft(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (batch, size, count) = (arg(args, 0), arg(args, 1) as u32, arg(args, 2) as u32);
        let (in_format, inputs) = (arg(args, 3) as u32, arg(args, 4));
        let out_format = arg(args, 5) as u32;
        let (outputs, flags) = (
            args.stack(0).unwrap_or(0),
            args.stack(1).unwrap_or(0) as u32,
        );
        let size = u64::from(size);
        let unknown_format = in_format > 1 || out_format > 1;
        if batch == 0 || count == 0 || count > 0x7fff_ffff || inputs == 0 || outputs == 0 {
            return Ok(BAD_POINTER);
        }
        if u64::from(flags) & 3 == 3 || unknown_format || !SIZES.contains(&size) {
            return Ok(BAD_POINTER);
        }
        let real = u64::from(flags) & REAL != 0;
        if size == 2048 && !real {
            return Ok(BAD_POINTER);
        }
        if !real || u64::from(flags) & !(REAL | NO_HEADER) != 0 || in_format != 0 {
            let detail = format!(
                "flags {flags:#x}, input format {in_format}: only a real transform of floats \
                 (flags 1 or 9, input format 0) is known"
            );
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        let Some(mut info) = guest::info(args, batch) else {
            return Ok(BAD_POINTER);
        };
        let mut pairs = Vec::new();
        for index in 0..u64::from(count) {
            let input = guest::pointer(args, inputs, index);
            let output = guest::pointer(args, outputs, index);
            let (Some(input), Some(output)) = (input, output) else {
                return Ok(BAD_POINTER);
            };
            pairs.push((input, output));
            // The records already pass the buffer's end: `records` says so for this pair.
            let end = HEADER + (index + 1) * (INPUT_RECORD + OUTPUT_RECORD);
            if info.offset.saturating_add(end) > info.size {
                break;
            }
        }
        let (offset, job) = match records(&mut info, size as usize, out_format, pairs) {
            Ok(kept) => kept,
            Err(code) => return Ok(code),
        };
        if !commit(args, batch, offset, info) {
            return Ok(BAD_POINTER);
        }
        self.keep(info.buffer, offset, job)?;
        Ok(0)
    }
}
