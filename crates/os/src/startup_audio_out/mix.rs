//! `sceAudioOutSetMixLevelPadSpk(handle, level)`: how loud a pad-speaker port (type 4) plays
//! into the mix, 0 to 32768 (unity); it scales the port's samples on top of its volume. Another
//! port type is INVALID_PORT_TYPE, a level outside the range INVALID_MIX_LEVEL; the port is
//! checked first (NOT_INIT, INVALID_PORT). `sceAudioOutSetVolume` (the other gain) is
//! registered here too.
//!
//! reference-matched: rps5e `audio/audio_out.rs:42-53,74,196,222,525-535` (the checks, their
//! codes and order, unity, the level applied to the port's samples); AnyPS5
//! `libSceAudioOut/tests/AudioOutMixLevelPadSpk.cpp:102-142` (the level and the volume multiply).

use std::sync::Arc;

use super::{AudioOut, LIBRARY, Port, poisoned};
use crate::audio_out::{INVALID_PORT_TYPE, VOLUME_0DB};
use crate::{Registry, RegistryError, Value};

const NAME: &str = "sceAudioOutSetMixLevelPadSpk";
pub(super) const PAD_SPEAKER: u64 = 4;
const INVALID_MIX_LEVEL: u64 = 0x8026_0014;

pub(super) fn register(
    registry: &mut Registry,
    state: &Arc<AudioOut>,
) -> Result<(), RegistryError> {
    let volume = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "b+uAV89IlxE",
        "sceAudioOutSetVolume",
        3,
        Arc::new(move |args| volume.set_volume(args)),
    )?;
    let state = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "wVwPU50pS1c",
        NAME,
        2,
        Arc::new(move |args| {
            let handle = args.integer(0).unwrap_or(0) & 0xffff_ffff;
            let level = args.integer(1).unwrap_or(0) as i32;
            let port = match state.port(NAME, handle)? {
                Ok(port) => port,
                Err(code) => return Ok(Value::Integer(code)),
            };
            let mut port = port.lock().map_err(|_| poisoned(NAME))?;
            if port.port_type != PAD_SPEAKER {
                return Ok(Value::Integer(INVALID_PORT_TYPE));
            }
            if !(0..=VOLUME_0DB).contains(&level) {
                return Ok(Value::Integer(INVALID_MIX_LEVEL));
            }
            port.mix_level = level;
            Ok(Value::Integer(0))
        }),
    )
}

/// The port's volume per channel with its mix level applied.
pub(super) fn volume(port: &Port) -> [i32; 8] {
    let mixed = |volume: i32| {
        let scaled = i64::from(volume) * i64::from(port.mix_level) / i64::from(VOLUME_0DB);
        i32::try_from(scaled).unwrap_or(i32::MAX)
    };
    std::array::from_fn(|channel| mixed(port.volume[channel]))
}
