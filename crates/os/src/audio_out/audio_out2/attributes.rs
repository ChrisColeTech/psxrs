//! A port's attributes, applied all or nothing (rps5e `port_set_attributes`, its checks in
//! its order): each used id once a call (else INVALID_PARAM); a held object's gain and
//! ambisonics are passed over; a null value is INVALID_PARAM; PCM's value is an 8-byte
//! pointer to the grain (null: silence for that grain), read whole at once (MEMORY_FAULT when
//! it cannot be); a gain array needs a float per channel, each finite and not negative;
//! ambisonics is an object's 4-byte component (`mix::valid_ambisonics`).

use super::format::Route;
use super::mix::valid_ambisonics;
use super::state::Port;
use super::{INVALID_PARAM, MEMORY_FAULT, read};
use crate::{Args, RegistryError};

const PCM: u32 = 0;
const GAIN: u32 = 1;
const AMBISONICS: u32 = 8;

/// One attribute entry with the start of its value (at most 64 bytes).
pub(crate) struct Entry {
    pub id: u32,
    pub value: u64,
    pub size: u64,
    pub bytes: Vec<u8>,
}

/// Whether the mix uses an attribute id.
pub(crate) fn used(id: u32) -> bool {
    matches!(id, PCM | GAIN | AMBISONICS)
}

fn word<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes
        .get(at..at + N)
        .and_then(|slice| slice.try_into().ok())
}

/// Applies `entries` to `port`, whose context's grains have `frames` frames.
pub(crate) fn apply(
    port: &mut Port,
    entries: &[Entry],
    frames: usize,
    args: &dyn Args,
) -> Result<u64, RegistryError> {
    let (mut pcm_address, mut gains, mut ambisonics) = (None, port.gains, port.ambisonics);
    let mut seen = 0u32;
    let channels = port.layout.channels;
    for entry in entries.iter().filter(|entry| used(entry.id)) {
        if seen & 1 << entry.id != 0 {
            return Ok(INVALID_PARAM);
        }
        seen |= 1 << entry.id;
        if entry.id != PCM && port.locked {
            continue;
        }
        if entry.value == 0 {
            return Ok(INVALID_PARAM);
        }
        match entry.id {
            PCM => match word::<8>(&entry.bytes, 0).filter(|_| entry.size >= 8) {
                Some(bytes) => pcm_address = Some(u64::from_le_bytes(bytes)),
                None => return Ok(INVALID_PARAM),
            },
            GAIN => {
                if entry.size < channels as u64 * 4 {
                    return Ok(INVALID_PARAM);
                }
                for (channel, gain) in gains.iter_mut().enumerate().take(channels) {
                    let value = word::<4>(&entry.bytes, channel * 4).map(f32::from_le_bytes);
                    match value.filter(|value| value.is_finite() && *value >= 0.0) {
                        Some(value) => *gain = value,
                        None => return Ok(INVALID_PARAM),
                    }
                }
            }
            _ => {
                let value = word::<4>(&entry.bytes, 0).map(u32::from_le_bytes);
                let object = port.route == Route::Object && entry.size == 4;
                match value.filter(|value| object && valid_ambisonics(*value)) {
                    Some(value) => ambisonics = value,
                    None => return Ok(INVALID_PARAM),
                }
            }
        }
    }
    let pcm = match pcm_address {
        Some(0) | None => Vec::new(),
        Some(address) => match read(args, address, port.layout.grain_bytes(frames)) {
            Some(pcm) => pcm,
            None => return Ok(MEMORY_FAULT),
        },
    };
    port.gains = gains;
    port.ambisonics = ambisonics;
    if let Some(address) = pcm_address {
        port.queue(address, pcm);
        port.locked = port.route == Route::Object;
    }
    Ok(0)
}
