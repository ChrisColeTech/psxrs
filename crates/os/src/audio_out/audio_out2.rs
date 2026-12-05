//! libSceAudioOut2, the PS5's audio output: users, contexts that render grains of `numGrains`
//! frames at 48 kHz, bed and object ports whose PCM a push mixes, speaker information and
//! arrays. Each context mixes its ports to one 16-bit stereo stream on the run's
//! `AudioHost`, the same host `libSceAudioOut`'s ports play on: a machine without an output
//! device plays it silently, paced as a device would, and says so once (ledger G49).
//!
//! reference-matched: rps5e `ps5hle/audio/audio_out2.rs` (codes `0x8026_80xx`, the 0x40-byte
//! context and port params, the 0x18-byte attribute entry, the 0x40-byte port state, the
//! 0x50-byte speaker info, the queue model, the defaults and sizes); AnyPS5
//! `libSceAudioOut/src/AudioOut2*.cpp` (one stereo mix per context and its folds, a second
//! `Initialize`, the speaker-array parameters, the grain limit). Where they differ the
//! choice is said where it is made.

mod attributes;
mod contexts;
mod format;
mod guest;
mod mix;
mod pace;
mod ports;
mod state;
mod system;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::registry::lifecycle::Lifecycle;
use crate::{Args, AudioHost, Registry, RegistryError, Value};
use guest::{arg, read, u32_at, u64_at, write};

const LIBRARY: &str = "libSceAudioOut2";

pub(crate) const INVALID_PARAM: u64 = 0x8026_8001;
pub(crate) const OUT_OF_RESOURCE: u64 = 0x8026_8002;
pub(crate) const ALREADY_INITIALIZED: u64 = 0x8026_8004;
pub(crate) const NOT_INITIALIZED: u64 = 0x8026_8006;
pub(crate) const BUSY: u64 = 0x8026_8007;
pub(crate) const NOT_READY: u64 = 0x8026_8008;
pub(crate) const INVALID_PORT: u64 = 0x8026_8009;
pub(crate) const INVALID_POINTER: u64 = 0x8026_800c;
pub(crate) const UNSUPPORTED_FORMAT: u64 = 0x8026_800e;
pub(crate) const INVALID_USER: u64 = 0x8026_8010;
pub(crate) const PORT_FULL: u64 = 0x8026_8012;
/// The kernel's EFAULT, for PCM that cannot be read (rps5e).
pub(crate) const MEMORY_FAULT: u64 = 0x8002_000e;

pub(crate) struct AudioOut2 {
    host: Arc<dyn AudioHost>,
    lifecycle: Arc<Lifecycle>,
    state: Mutex<state::State>,
    started: Instant,
}

type Call = fn(&AudioOut2, &dyn Args) -> Result<u64, RegistryError>;

impl AudioOut2 {
    fn lock(&self, name: &'static str) -> Result<MutexGuard<'_, state::State>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(name, "state", "lock poisoned"))
    }

    /// The time since the library was registered: the queues' clock.
    fn now(&self) -> Duration {
        self.started.elapsed()
    }
}

/// Registers the 19 functions over the run's audio host.
pub(crate) fn register(
    registry: &mut Registry,
    host: Arc<dyn AudioHost>,
) -> Result<(), RegistryError> {
    let service = Arc::new(AudioOut2 {
        host,
        lifecycle: registry.lifecycle(),
        state: Mutex::new(state::State::default()),
        started: Instant::now(),
    });
    let rows: [(&str, &str, Call); 19] = [
        (
            "g2tViFIohHE",
            "sceAudioOut2Initialize",
            AudioOut2::initialize,
        ),
        (
            "xywYcRB7nbQ",
            "sceAudioOut2UserCreate",
            AudioOut2::user_create,
        ),
        (
            "IaZXJ9M79uo",
            "sceAudioOut2UserDestroy",
            AudioOut2::user_destroy,
        ),
        (
            "pDmme7Bgm6E",
            "sceAudioOut2ContextQueryMemory",
            AudioOut2::query_memory,
        ),
        (
            "t5YrizufpQc",
            "sceAudioOut2ContextResetParam",
            AudioOut2::reset_param,
        ),
        (
            "0x6o1VVAYSY",
            "sceAudioOut2ContextCreate",
            AudioOut2::context_create,
        ),
        (
            "on6ZH7Abo10",
            "sceAudioOut2ContextDestroy",
            AudioOut2::context_destroy,
        ),
        (
            "4dq2rblWlg0",
            "sceAudioOut2ContextSetAttributes",
            AudioOut2::context_attributes,
        ),
        ("aII9h5nli9U", "sceAudioOut2ContextPush", AudioOut2::push),
        (
            "PE2zHMqLSHs",
            "sceAudioOut2ContextAdvance",
            AudioOut2::advance,
        ),
        (
            "JK2wamZPzwM",
            "sceAudioOut2PortCreate",
            AudioOut2::port_create,
        ),
        (
            "cd+Rtw+D1x8",
            "sceAudioOut2PortDestroy",
            AudioOut2::port_destroy,
        ),
        (
            "8XTArSPyWHk",
            "sceAudioOut2PortSetAttributes",
            AudioOut2::port_attributes,
        ),
        (
            "gatEUKG+Ea4",
            "sceAudioOut2PortGetState",
            AudioOut2::port_state,
        ),
        (
            "DImz2Ft9E2g",
            "sceAudioOut2GetSpeakerInfo",
            AudioOut2::speaker_info,
        ),
        (
            "G1YOKDJYX2Y",
            "sceAudioOut2GetSpeakerArrayMemorySize",
            AudioOut2::array_size,
        ),
        (
            "+k91hoTuoA8",
            "sceAudioOut2SpeakerArrayCreate",
            AudioOut2::array_create,
        ),
        (
            "erCWQR5eKiQ",
            "sceAudioOut2SpeakerArrayDestroy",
            AudioOut2::array_destroy,
        ),
        (
            "TViD1EZXkNI",
            "sceAudioOut2Set3DLatency",
            AudioOut2::latency,
        ),
    ];
    for (nid, name, call) in rows {
        let service = Arc::clone(&service);
        let entry = move |args: &dyn Args| call(&service, args).map(Value::Integer);
        registry.register(LIBRARY, nid, name, Arc::new(entry))?;
    }
    Ok(())
}
