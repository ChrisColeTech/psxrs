//! `sceAudioOutOutputs(params, count)`: a list of 16-byte entries, each a port handle (at 0)
//! and a buffer (at 8), played in order as `sceAudioOutOutput` plays one. The first failure
//! ends the list with its code; otherwise the last buffer's count is returned.
//! reference-matched: shadPS4Plus `audio/audioout.cpp` (`sceAudioOutOutputs`) and
//! `audioout.h` (`OrbisAudioOutOutputParam`).

use std::sync::Arc;

use crate::audio_out::{INVALID_POINTER, PORTS};
use crate::startup_audio_out::AudioOut;
use crate::{Args, RegistryError, Value};

const LIBRARY: &str = "libSceAudioOut";
const ENTRY_BYTES: u64 = 16;
/// Console error codes have the top bit of their 32 set.
const ERROR_BIT: u64 = 0x8000_0000;

/// Registers `sceAudioOutOutput` and `sceAudioOutOutputs` over the ports.
pub(crate) fn register(
    registry: &mut crate::Registry,
    audio: &Arc<AudioOut>,
) -> Result<(), RegistryError> {
    let (one, many) = (Arc::clone(audio), Arc::clone(audio));
    registry.register_with_arity(
        LIBRARY,
        "QOQtbeDqsT4",
        "sceAudioOutOutput",
        2,
        Arc::new(move |args| {
            let (handle, pointer) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            one.play(args, handle, pointer)
        }),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "w3PdaSTSwGE",
        "sceAudioOutOutputs",
        2,
        Arc::new(move |args| outputs(&many, args)),
    )
}

fn outputs(audio: &AudioOut, args: &dyn Args) -> Result<Value, RegistryError> {
    let (list, count) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    let mut last = Value::Integer(0);
    // a title has at most one buffer per port to play
    for index in 0..(count & 0xffff_ffff).min(PORTS as u64) {
        let mut entry = [0u8; ENTRY_BYTES as usize];
        if list == 0
            || args
                .read_memory(list + index * ENTRY_BYTES, &mut entry)
                .is_err()
        {
            return Ok(Value::Integer(INVALID_POINTER));
        }
        let word = |at: usize| {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&entry[at..at + 8]);
            u64::from_le_bytes(bytes)
        };
        last = audio.play(args, word(0) & 0xffff_ffff, word(8))?;
        if matches!(last, Value::Integer(code) if code & ERROR_BIT != 0) {
            break;
        }
    }
    Ok(last)
}
