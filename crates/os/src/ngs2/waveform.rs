//! `sceNgs2ParseWaveformData`: a RIFF/WAVE image described as a `SceNgs2WaveformInfo` whose
//! one block is the whole data chunk, so a title can hand it straight to a sampler voice.
//! Carried: 16-bit and float PCM (`fmt ` tags 1 and 3, and the extensible tag over them).
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/waveform.rs:101-133` (the info
//! image), `:160-300` (the chunk walk: `fmt `, `data`, the `smpl` loop points; a missing
//! format or empty data is not a waveform), `mod.rs:1087-1100` (the codes). Other containers
//! (`VAGp`) and codecs (ATRAC9, the other PCM widths) stop the run by name.

use super::control::refuse;
use super::layout::{PCM_F32, PCM_I16, WAVEFORM_INFO_BYTES, u32_at};
use crate::RegistryError;

const NAME: &str = "sceNgs2ParseWaveformData";
const TAG_PCM: u32 = 1;
const TAG_FLOAT: u32 = 3;
const TAG_EXTENSIBLE: u32 = 0xfffe;
/// Where the extensible format keeps its real tag: the first two bytes of the sub-format.
const SUB_FORMAT: usize = 24;
const BLOCKS: usize = 0x48;

fn u16_at(bytes: &[u8], at: usize) -> u32 {
    match bytes.get(at..at + 2) {
        Some(field) => u32::from(u16::from_le_bytes([field[0], field[1]])),
        None => 0,
    }
}

/// The waveform info of `image`; None when it is no RIFF/WAVE with a format and data.
pub(crate) fn parse(image: &[u8]) -> Result<Option<[u8; WAVEFORM_INFO_BYTES]>, RegistryError> {
    if image.get(..4) == Some(b"VAGp") {
        return Err(refuse(format!("{NAME}: a VAG waveform")));
    }
    if image.get(..4) != Some(b"RIFF") || image.get(8..12) != Some(b"WAVE") {
        return Ok(None);
    }
    let (mut format, mut data, mut loops) = (None, None, (0, 0));
    let mut offset = 12;
    while offset + 8 <= image.len() {
        let size = u32_at(image, offset + 4) as usize;
        let body = offset + 8;
        let chunk = &image[body..body + size.min(image.len() - body)];
        match &image[offset..offset + 4] {
            b"fmt " if chunk.len() >= 16 => format = Some(chunk),
            b"data" => data = Some((body as u32, chunk.len() as u32)),
            b"smpl" if chunk.len() >= 0x3c && u32_at(chunk, 0x1c) != 0 => {
                loops = (u32_at(chunk, 0x2c), u32_at(chunk, 0x30));
            }
            _ => {}
        }
        offset = body.saturating_add(size).saturating_add(size & 1);
    }
    let (Some(format), Some((data_offset, data_size))) = (format, data) else {
        return Ok(None);
    };
    let mut tag = u16_at(format, 0);
    if tag == TAG_EXTENSIBLE && format.len() >= SUB_FORMAT + 2 {
        tag = u16_at(format, SUB_FORMAT);
    }
    let (channels, rate) = (u16_at(format, 2).max(1), u32_at(format, 4));
    let (align, bits) = (u16_at(format, 12), u16_at(format, 14));
    let kind = match (tag, bits) {
        (TAG_PCM, 16) => PCM_I16,
        (TAG_FLOAT, 32) => PCM_F32,
        _ => {
            return Err(refuse(format!(
                "{NAME}: a WAVE of format {tag:#x}, {bits} bits"
            )));
        }
    };
    if data_size == 0 || align == 0 {
        return Ok(None);
    }
    let samples = data_size / align;
    let mut info = [0u8; WAVEFORM_INFO_BYTES];
    let fields = [
        (0x00, kind),
        (0x04, channels),
        (0x08, if rate == 0 { 48_000 } else { rate }),
        (0x18, data_offset),
        (0x1c, data_size),
        (0x20, loops.0),
        (
            0x24,
            if loops.1 == 0 {
                samples.saturating_sub(1)
            } else {
                loops.1
            },
        ),
        (0x28, samples),
        // one frame is one unit of `align` bytes holding one sample
        (0x2c, align),
        (0x30, 1),
        (0x34, 1),
        (0x38, align),
        (0x3c, 1),
        (0x44, 1),
        (BLOCKS, data_offset),
        (BLOCKS + 8, data_size),
        (BLOCKS + 0x18, samples),
    ];
    for (at, value) in fields {
        info[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok(Some(info))
}
