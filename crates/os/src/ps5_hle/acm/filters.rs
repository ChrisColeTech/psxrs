//! The reverb's filters and outputs as the title lays them out: a filter is 32 bytes
//! `{block u32, blocks u32, channels u32, format u32, metadata u64, channel buffers u64}`, a
//! channel buffer 16 `{samples u64, metadata u64}`, and an output 24 bytes `{block u32,
//! channels u32, overlap buffers u64, output buffers u64}` (GTA VI's own fields follow its 24
//! bytes, so nothing more is read; `reverb` says which buffer is which).
//!
//! reference-matched: AnyPS5 `SceTypes.hpp` (`AcmReverbFilter`, `AcmReverbBuffer`, the first
//! 24 bytes of `AcmReverbOutput`) and `Export.cpp` (the checks, their order and codes).

use super::guest::{pointer, u32_at, u64_at};
use super::run::Filter;
use super::{ALIGNMENT, BAD_POINTER};
use crate::{Args, RegistryError};

fn unknown(detail: String) -> RegistryError {
    RegistryError::new("Unimplemented", "sceAcm_ConvReverb_SharedInput", detail)
}

fn words(args: &dyn Args, at: u64) -> Option<[u32; 4]> {
    let word = |index: u64| u32_at(args, at + 4 * index);
    Some([word(0)?, word(1)?, word(2)?, word(3)?])
}

/// `{samples, metadata}` of the `index`th buffer of the list at `list`.
pub(super) fn buffer(args: &dyn Args, list: u64, index: u64) -> Option<(u64, u64)> {
    let at = pointer(args, list, index).filter(|at| *at != 0)?;
    Some((u64_at(args, at)?, u64_at(args, at + 8)?))
}

/// A filter, its gain and its output for `inputs` input channels of `block` samples: the
/// filter to run, or the code. Block metadata (no title uses it) stops by name.
pub(super) fn read(
    args: &dyn Args,
    (filter_at, output_at, gain): (u64, u64, f32),
    block: u32,
    inputs: usize,
) -> Result<Result<Filter, u64>, RegistryError> {
    let fields = (
        words(args, filter_at),
        u64_at(args, filter_at + 0x10),
        u64_at(args, filter_at + 0x18),
    );
    let output = (
        words(args, output_at),
        u64_at(args, output_at + 8),
        u64_at(args, output_at + 0x10),
    );
    let ((Some(filter), Some(metadata), Some(list)), (Some(output), Some(overlaps), Some(outs))) =
        (fields, output)
    else {
        return Ok(Err(BAD_POINTER));
    };
    let [size, blocks, channels, format] = filter;
    let wanted = inputs.max(channels as usize) as u32;
    let routed = channels as usize == inputs || inputs == 1 || channels == 1;
    if list == 0 || overlaps == 0 || outs == 0 || size != block || output[0] != block {
        return Ok(Err(BAD_POINTER));
    }
    if channels == 0 || output[1] != wanted || !routed {
        return Ok(Err(BAD_POINTER));
    }
    if metadata & 3 != 0 {
        return Ok(Err(ALIGNMENT));
    }
    if format > 1 {
        return Ok(Err(BAD_POINTER));
    }
    if metadata != 0 {
        return Err(unknown(format!("filter block metadata {metadata:#x}")));
    }
    let mut kept = Filter {
        blocks,
        format,
        channels: Vec::new(),
        gain,
        overlap: Vec::new(),
        output: Vec::new(),
    };
    for index in 0..u64::from(channels) {
        let Some((samples, metadata)) = buffer(args, list, index).filter(|(at, _)| *at != 0) else {
            return Ok(Err(BAD_POINTER));
        };
        if metadata & 3 != 0 || samples & 127 != 0 {
            return Ok(Err(ALIGNMENT));
        }
        if metadata != 0 {
            return Err(unknown(format!("channel block metadata {metadata:#x}")));
        }
        kept.channels.push(samples);
    }
    for index in 0..u64::from(wanted) {
        let pair = (pointer(args, overlaps, index), pointer(args, outs, index));
        let (Some(overlap), Some(out)) = pair else {
            return Ok(Err(BAD_POINTER));
        };
        if overlap == 0 || out == 0 {
            return Ok(Err(BAD_POINTER));
        }
        if (overlap | out) & 127 != 0 {
            return Ok(Err(ALIGNMENT));
        }
        kept.overlap.push(overlap);
        kept.output.push(out);
    }
    Ok(Ok(kept))
}
