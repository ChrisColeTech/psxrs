//! `sceNgs2VoiceControl`: a list of parameter blocks, each headed by its size (u16), the
//! offset to the next (i16, 0 ends the list) and its id (rack id in the high half, parameter
//! in the low). Parameters every voice takes: 1 matrix levels, 2 port volume, 3 port matrix,
//! 4 port delay, 5 patch, 6 event. Sampler: 0 setup, 1 waveform blocks, 4 exit loop, 5 pitch.
//! Submixer: 0 setup. Mastering: 0 setup, 1 output matrix, 4 gain, 5 output.
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/engine.rs:1430-1470` (the walk; a
//! play event on a voice without channels is `INVALID_VOICE_ACCESS`), `:1472-1525` (the common
//! parameters; a patch to a rack handle reaches its first voice), `:1575-1618` (mastering),
//! `:1762-1800` (sampler), `:1023-1050` (events). A parameter this does not carry (callbacks,
//! filters, envelopes, a port delay, the limiter...) stops the run by its id: the reference
//! logs and ignores them.

use super::layout::{CHANNELS, INVALID_VOICE_ACCESS, f32_at, u32_at, u64_at};
use super::model::{Engine, Play, RackKind, voice_handle};
use crate::{Args, RegistryError};

const NAME: &str = "sceNgs2VoiceControl";
const HEAD_BYTES: usize = 8;
/// The largest parameter block this reads: the sampler setup with its format.
const BODY_BYTES: usize = 40;
const LIST_LIMIT: usize = 4096;
const EVENT: u32 = 6;
const EVENT_PLAY: u32 = 1;
/// An event block that names no event: Burst Re:Newal sends one to its mastering voice
/// before anything else. The voice is left as it is and the list goes on, as the reference
/// does for an id it does not know (rps5e `engine.rs:1053`); the code the console answers
/// is not measured, and success is what a title that ships this call is sure to accept.
const NO_EVENT: u32 = 0;
const MASTERING_GAIN_LIMIT: f32 = 32.0;
const PITCH_LIMIT: f32 = 4.0;
const LEVELS_LIMIT: usize = CHANNELS * CHANNELS;

pub(crate) fn refuse(what: String) -> RegistryError {
    RegistryError::new("Unimplemented", "libSceNgs2", what)
}

/// Walks the list at `list` for the voice `handle`; the console code it ends with.
pub(crate) fn control(
    engine: &mut Engine,
    args: &dyn Args,
    handle: u64,
    list: u64,
) -> Result<u64, RegistryError> {
    let mut address = list;
    for _ in 0..LIST_LIMIT {
        let mut body = [0u8; BODY_BYTES];
        args.read_memory(address, &mut body[..HEAD_BYTES])?;
        let size = usize::from(u16::from_le_bytes([body[0], body[1]]));
        let next = i16::from_le_bytes([body[2], body[3]]);
        let length = size.clamp(HEAD_BYTES, BODY_BYTES);
        args.read_memory(address, &mut body[..length])?;
        let code = apply(engine, args, handle, &body[..length])?;
        if code != 0 || next == 0 {
            return Ok(code);
        }
        address = address.wrapping_add(i64::from(next) as u64);
    }
    Err(refuse(format!("{NAME}: a parameter list without an end")))
}

fn levels(args: &dyn Args, address: u64, count: u32) -> Result<Vec<f32>, RegistryError> {
    let mut bytes = vec![0u8; (count as usize).min(LEVELS_LIMIT) * 4];
    if address != 0 {
        args.read_memory(address, &mut bytes)?;
    }
    let (words, _) = bytes.as_chunks::<4>();
    Ok(words.iter().map(|raw| f32::from_le_bytes(*raw)).collect())
}

fn apply(
    engine: &mut Engine,
    args: &dyn Args,
    handle: u64,
    block: &[u8],
) -> Result<u64, RegistryError> {
    let id = u32_at(block, 4);
    let (family, parameter) = (id >> 16, id & 0xffff);
    let (first, second, wide) = (u32_at(block, 8), u32_at(block, 12), u64_at(block, 16));
    // a patch names a voice, or a rack (its first voice)
    let target = match engine.racks.contains_key(&wide) {
        true => voice_handle(wide, 0),
        false => wide,
    };
    let Some(voice) = engine.voices.get_mut(&handle) else {
        return Ok(super::layout::INVALID_VOICE_HANDLE);
    };
    let kind = voice.kind;
    let unknown = move || refuse(format!("{NAME}: parameter {id:#x} on a {kind:?} voice"));
    match (family, parameter, kind) {
        (0, 1, _) => {
            let matrix = voice.matrices.get_mut(first as usize).ok_or_else(unknown)?;
            *matrix = levels(args, wide, second)?;
        }
        (0, 2, _) => {
            voice
                .ports
                .get_mut(first as usize)
                .ok_or_else(unknown)?
                .volume = f32_at(block, 12)
        }
        (0, 3, _) => {
            let port = voice.ports.get_mut(first as usize).ok_or_else(unknown)?;
            port.matrix = usize::try_from(second as i32).ok();
        }
        (0, 4, _) if second == 0 => {}
        (0, 5, _) => {
            voice
                .ports
                .get_mut(first as usize)
                .ok_or_else(unknown)?
                .target = target
        }
        (0, EVENT, _) => {
            if first == EVENT_PLAY && voice.channels == 0 {
                return Ok(INVALID_VOICE_ACCESS);
            }
            voice.play = match (first, voice.play) {
                (1, Play::Empty | Play::Stopped) => Play::Playing,
                (2, Play::Playing | Play::Paused) => Play::Stopped,
                (4 | 8, _) => Play::Empty,
                (16, Play::Playing) => Play::Paused,
                (32, Play::Paused) => Play::Playing,
                (NO_EVENT | 1 | 2 | 16 | 32, state) => state,
                (event, _) => {
                    let what = format!(
                        "{NAME}: event {event:#x} on a {kind:?} voice (block {block:02x?})"
                    );
                    return Err(refuse(what));
                }
            };
        }
        (0x1000, _, RackKind::Sampler) => {
            return super::sampler_control::apply(voice, args, parameter, block);
        }
        (0x2000, 0, RackKind::Submixer) | (0x3000, 0, RackKind::Mastering) => {
            if first as usize > CHANNELS {
                return Err(refuse(format!("{NAME}: a voice of {first} channels")));
            }
            voice.channels = first as usize;
            voice.gains = (1.0, 1.0);
        }
        (0x3000, 1, RackKind::Mastering) => voice.output_matrix = levels(args, wide, second)?,
        (0x3000, 4, RackKind::Mastering) => {
            let gain =
                |at: usize| f32_at(block, at).clamp(-MASTERING_GAIN_LIMIT, MASTERING_GAIN_LIMIT);
            voice.gains = (gain(8), gain(12));
        }
        (0x3000, 5, RackKind::Mastering) => voice.output = first as usize,
        _ => return Err(unknown()),
    }
    Ok(0)
}

pub(crate) fn pitch(ratio: f32) -> Option<f32> {
    ratio.is_finite().then(|| ratio.clamp(0.0, PITCH_LIMIT))
}
