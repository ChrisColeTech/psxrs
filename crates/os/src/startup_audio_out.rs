//! `libSceAudioOut`: the five functions the DUMPS titles import. Reference-matched: shadPS4
//! `core/libraries/audio/audioout.cpp` (argument checks and their order, handles, the blocking
//! output); the facts are tabled in docs/waves/X8.md.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::audio_out::{
    ALREADY_INIT, AudioHost, AudioSink, Format, INVALID_POINTER, INVALID_PORT, NOT_INIT, PORT_FULL,
    PORTS, SAMPLE_RATE, VOLUME_0DB, requested, to_pcm,
};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAudioOut";
/// Volumes are four-byte integers, one per channel.
const VOLUME_BYTES: u64 = 4;

struct Port {
    format: Format,
    frames: usize,
    volume: [i32; 2],
    sink: Box<dyn AudioSink>,
}

type Slot = Option<Arc<Mutex<Port>>>;

pub(crate) struct AudioOut {
    host: Arc<dyn AudioHost>,
    lifecycle: Arc<crate::registry::lifecycle::Lifecycle>,
    initialized: AtomicBool,
    ports: Mutex<Vec<Slot>>,
}

fn poisoned(name: &'static str) -> RegistryError {
    RegistryError::new(name, "state", "lock poisoned")
}

impl AudioOut {
    /// The open port a handle names (handles count from one), or the console error.
    fn port(
        &self,
        name: &'static str,
        handle: u64,
    ) -> Result<Result<Arc<Mutex<Port>>, u64>, RegistryError> {
        if !self.initialized.load(Ordering::SeqCst) {
            return Ok(Err(NOT_INIT));
        }
        let ports = self.ports.lock().map_err(|_| poisoned(name))?;
        let slot = usize::try_from(handle)
            .ok()
            .and_then(|handle| handle.checked_sub(1))
            .and_then(|index| ports.get(index));
        Ok(slot.and_then(Clone::clone).ok_or(INVALID_PORT))
    }

    fn open(&self, args: &dyn Args) -> Result<Value, RegistryError> {
        const NAME: &str = "sceAudioOutOpen";
        if !self.initialized.load(Ordering::SeqCst) {
            return Ok(Value::Integer(NOT_INIT));
        }
        let argument = |index: usize| args.integer(index).unwrap_or(0) & 0xffff_ffff;
        let frames = argument(3);
        let format = match requested(argument(1), frames, argument(4), argument(5)) {
            Ok(Some(format)) => format,
            Ok(None) => {
                let detail = format!("format {}: eight channels", argument(5) & 0xff);
                return Err(RegistryError::new("Unimplemented", NAME, detail));
            }
            Err(code) => return Ok(Value::Integer(code)),
        };
        let mut ports = self.ports.lock().map_err(|_| poisoned(NAME))?;
        let Some(index) = ports.iter().position(Option::is_none) else {
            return Ok(Value::Integer(PORT_FULL));
        };
        let sink = self.host.open(SAMPLE_RATE, format.channels)?;
        ports[index] = Some(Arc::new(Mutex::new(Port {
            format,
            frames: frames as usize,
            volume: [VOLUME_0DB; 2],
            sink,
        })));
        Ok(Value::Integer(index as u64 + 1))
    }

    /// Plays one buffer on a port and blocks as the sink does: `sceAudioOutOutput`'s work.
    /// A null buffer plays nothing.
    pub(crate) fn play(
        &self,
        args: &dyn Args,
        handle: u64,
        pointer: u64,
    ) -> Result<Value, RegistryError> {
        const NAME: &str = "sceAudioOutOutput";
        let port = match self.port(NAME, handle & 0xffff_ffff)? {
            Ok(port) => port,
            Err(code) => return Ok(Value::Integer(code)),
        };
        let mut port = port.lock().map_err(|_| poisoned(NAME))?;
        if pointer == 0 {
            return Ok(Value::Integer(0));
        }
        let samples = port.frames * usize::from(port.format.channels);
        let mut guest = vec![0u8; samples * port.format.sample_bytes()];
        if args.read_memory(pointer, &mut guest).is_err() {
            return Ok(Value::Integer(INVALID_POINTER));
        }
        let pcm = to_pcm(port.format, &port.volume, &guest);
        port.sink
            .write_cancellable(&pcm, &|| self.lifecycle.check_running(NAME))?;
        Ok(Value::Integer(samples as u64))
    }

    /// Bit n of the flags selects channel n of the volume array.
    fn set_volume(&self, args: &dyn Args) -> Result<Value, RegistryError> {
        const NAME: &str = "sceAudioOutSetVolume";
        let argument = |index: usize| args.integer(index).unwrap_or(0);
        let port = match self.port(NAME, argument(0) & 0xffff_ffff)? {
            Ok(port) => port,
            Err(code) => return Ok(Value::Integer(code)),
        };
        let mut port = port.lock().map_err(|_| poisoned(NAME))?;
        let (flags, pointer) = (argument(1), argument(2));
        for channel in 0..usize::from(port.format.channels) {
            if flags & (1 << channel) == 0 {
                continue;
            }
            let mut bytes = [0u8; 4];
            let address = pointer.wrapping_add(channel as u64 * VOLUME_BYTES);
            if pointer == 0 || args.read_memory(address, &mut bytes).is_err() {
                return Ok(Value::Integer(INVALID_POINTER));
            }
            port.volume[channel] = i32::from_le_bytes(bytes);
        }
        Ok(Value::Integer(0))
    }

    fn close(&self, args: &dyn Args) -> Result<Value, RegistryError> {
        const NAME: &str = "sceAudioOutClose";
        let handle = args.integer(0).unwrap_or(0) & 0xffff_ffff;
        if let Err(code) = self.port(NAME, handle)? {
            return Ok(Value::Integer(code));
        }
        let mut ports = self.ports.lock().map_err(|_| poisoned(NAME))?;
        // The handle was just checked: it is one to `PORTS`.
        ports[handle as usize - 1] = None;
        Ok(Value::Integer(0))
    }
}

/// Registers `libSceAudioOut` and the PS5's `libSceAudioOut2` with the host that plays their
/// ports.
pub fn register_audio_out(
    registry: &mut Registry,
    host: Arc<dyn AudioHost>,
) -> Result<(), RegistryError> {
    crate::audio_out::audio_out2::register(registry, Arc::clone(&host))?;
    let state = Arc::new(AudioOut {
        host,
        lifecycle: registry.lifecycle(),
        initialized: AtomicBool::new(false),
        ports: Mutex::new((0..PORTS).map(|_| None).collect()),
    });
    let init = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "JfEPXVxhFqA",
        "sceAudioOutInit",
        0,
        Arc::new(move |_| {
            let already = init.initialized.swap(true, Ordering::SeqCst);
            Ok(Value::Integer(if already { ALREADY_INIT } else { 0 }))
        }),
    )?;
    let open = Arc::clone(&state);
    registry.register(
        LIBRARY,
        "ekNvsT22rsY",
        "sceAudioOutOpen",
        Arc::new(move |args| open.open(args)),
    )?;
    crate::startup_audio_outputs::register(registry, &state)?;
    let volume = Arc::clone(&state);
    registry.register_with_arity(
        LIBRARY,
        "b+uAV89IlxE",
        "sceAudioOutSetVolume",
        3,
        Arc::new(move |args| volume.set_volume(args)),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "s1--uE9mBFw",
        "sceAudioOutClose",
        1,
        Arc::new(move |args| state.close(args)),
    )
}
