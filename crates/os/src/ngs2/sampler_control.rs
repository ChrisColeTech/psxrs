//! The sampler voice's own parameters: 0 setup (a `SceNgs2WaveformFormat` at 8: type,
//! channels, rate), 1 waveform blocks (data pointer at 8, flags at 16, count at 20, block
//! array pointer at 24), 4 exit loop, 5 pitch (a ratio, kept within 0..4). Block flags: 1 more
//! blocks will follow, 2 a block plays what its data holds, 4 the queue is cleared first,
//! 0x10 a block without data is silence.
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/engine.rs:1769-1800, 1838-1920`.
//! Only 16-bit and float PCM are decoded; VAG, ATRAC9 and the other PCM widths stop the run
//! by name at setup.

use super::control::{pitch, refuse};
use super::layout::{BLOCK_BYTES, CHANNELS, PCM_F32, PCM_I16, f32_at, u32_at, u64_at};
use super::model::Voice;
use super::sampler::Block;
use crate::{Args, RegistryError};

const NAME: &str = "sceNgs2VoiceControl";
const FLAG_STREAMING: u32 = 1;
const FLAG_DATA_ONLY: u32 = 2;
const FLAG_RESET: u32 = 4;
const FLAG_SILENCE: u32 = 0x10;
const BLOCKS_LIMIT: u32 = 4096;

pub(crate) fn apply(
    voice: &mut Voice,
    args: &dyn Args,
    parameter: u32,
    block: &[u8],
) -> Result<u64, RegistryError> {
    match parameter {
        0 => {
            let (kind, channels, rate) = (u32_at(block, 8), u32_at(block, 12), u32_at(block, 16));
            if !matches!(kind, PCM_I16 | PCM_F32) {
                return Err(refuse(format!("{NAME}: sampler waveform type {kind:#x}")));
            }
            if channels == 0 || channels as usize > CHANNELS || rate == 0 {
                let shape = format!("{channels} channels at {rate} Hz");
                return Err(refuse(format!("{NAME}: a sampler waveform of {shape}")));
            }
            voice.channels = channels as usize;
            voice.sampler.clear();
            (voice.sampler.float, voice.sampler.rate) = (kind == PCM_F32, rate);
            (voice.sampler.pitch, voice.sampler.streaming) = (None, false);
        }
        1 => queue(voice, args, block)?,
        4 => {
            let looping = voice
                .sampler
                .blocks
                .iter_mut()
                .find(|block| block.repeats != 0);
            if let Some(block) = looping {
                block.repeats = 0;
            }
        }
        5 => match pitch(f32_at(block, 8)) {
            Some(ratio) => voice.sampler.pitch = Some(ratio),
            None => {
                return Err(refuse(format!(
                    "{NAME}: a pitch ratio that is not a number"
                )));
            }
        },
        other => {
            let id = 0x1000_0000 | other;
            return Err(refuse(format!("{NAME}: sampler parameter {id:#x}")));
        }
    }
    Ok(0)
}

fn queue(voice: &mut Voice, args: &dyn Args, block: &[u8]) -> Result<(), RegistryError> {
    let (data, flags) = (u64_at(block, 8), u32_at(block, 16));
    let (count, array) = (u32_at(block, 20).min(BLOCKS_LIMIT), u64_at(block, 24));
    let known = FLAG_STREAMING | FLAG_DATA_ONLY | FLAG_RESET | FLAG_SILENCE;
    if flags & !known != 0 {
        return Err(refuse(format!("{NAME}: waveform block flags {flags:#x}")));
    }
    if voice.channels == 0 {
        return Err(refuse(format!(
            "{NAME}: waveform blocks before the sampler setup"
        )));
    }
    let mut raw = vec![0u8; count as usize * BLOCK_BYTES];
    if count != 0 {
        args.read_memory(array, &mut raw)?;
    }
    let sampler = &mut voice.sampler;
    if flags & FLAG_RESET != 0 {
        sampler.clear();
    }
    sampler.streaming = flags & FLAG_STREAMING != 0;
    let frame_bytes = sampler.frame_bytes(voice.channels);
    for entry in raw.as_chunks::<BLOCK_BYTES>().0 {
        let (offset, size) = (u64_at(entry, 0), u64_at(entry, 8));
        let (mut repeats, mut skip) = (u32_at(entry, 16), u64::from(u32_at(entry, 20)));
        let mut frames = u64::from(u32_at(entry, 24));
        let held = size / frame_bytes;
        if flags & FLAG_DATA_ONLY != 0 {
            (repeats, skip, frames) = (0, 0, held);
        }
        let silent = size == 0 && flags & FLAG_SILENCE != 0;
        if !silent && skip + frames > held {
            // a streamed block ends where its data does; a looping one must hold it all
            if repeats != 0 {
                continue;
            }
            frames = held.saturating_sub(skip);
        }
        if frames == 0 {
            continue;
        }
        sampler.blocks.push_back(Block {
            data: if silent {
                0
            } else {
                data + offset + skip * frame_bytes
            },
            frames: frames.min(u64::from(u32::MAX)) as u32,
            repeats,
        });
    }
    Ok(())
}
