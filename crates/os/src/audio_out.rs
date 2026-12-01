//! libSceAudioOut: `sceAudioOutInit`, `sceAudioOutOpen`, `sceAudioOutClose`,
//! `sceAudioOutSetVolume`, `sceAudioOutOutput` and `sceAudioOutOutputs`. A port is a host output
//! (`AudioSink`, the wave-out device in a run) at 48 kHz; an output call converts the port's
//! buffer of frames to 16-bit stereo with the port's channel volumes (`audio_out_mix.rs`), plays
//! it, and returns when the device takes the next buffer: the pacing a title's audio thread
//! relies on. The answer is the number of samples sent (frames x channels).
//! reference-matched: shadPS4Plus `audio/audioout.cpp:263-270` (a second init ALREADY_INIT),
//! `:272-327` (open's checks in order: NOT_INIT; port types 0-4, 126, 127 else
//! INVALID_PORT_TYPE; a rate other than 48000 INVALID_SAMPLE_FREQ; a length that is not a
//! multiple of 256 up to 2048 INVALID_SIZE; formats 0-7 and attributes 0-2 else INVALID_FORMAT;
//! 22 ports, PORT_FULL; the handle is the port number from 1; volumes start at 0 dB = 32768),
//! `:329-357` (output: NOT_INIT, INVALID_PORT; a null buffer sends nothing), `:447-473`
//! (volume: one `s32` per channel, chosen by the flag's bits), `audioout_error.h`.

use std::sync::{Arc, Mutex};

use crate::audio_out_mix::{Format, to_stereo};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAudioOut";
const INVALID_PORT: u64 = 0x8026_0003;
const PORT_FULL: u64 = 0x8026_0005;
const INVALID_SIZE: u64 = 0x8026_0006;
const INVALID_FORMAT: u64 = 0x8026_0007;
const INVALID_SAMPLE_FREQ: u64 = 0x8026_0008;
const INVALID_PORT_TYPE: u64 = 0x8026_000a;
const ALREADY_INIT: u64 = 0x8026_000e;
const NOT_INIT: u64 = 0x8026_000f;
const PORTS: usize = 22;
const SAMPLE_RATE: u32 = 48_000;
pub(crate) const VOLUME_0DB: i32 = 32_768;

/// A host audio output that plays interleaved 16-bit stereo frames and blocks at its own rate.
pub trait AudioSink: Send {
    fn play(&mut self, stereo: &[i16]) -> Result<(), String>;
}

/// Opens a sink for a sample rate.
pub type AudioOpener = Arc<dyn Fn(u32) -> Result<Box<dyn AudioSink>, String> + Send + Sync>;

struct Port {
    format: Format,
    frames: usize,
    volume: [i32; 8],
    sink: Box<dyn AudioSink>,
}

#[derive(Default)]
struct Service {
    initialized: Mutex<bool>,
    ports: [Mutex<Option<Port>>; PORTS],
}

type Function = fn(&dyn Args, &Service, &AudioOpener) -> Result<u64, RegistryError>;

fn poisoned(_: impl Sized) -> RegistryError {
    RegistryError::new(LIBRARY, "state", "lock poisoned")
}

pub fn register_audio_out(
    registry: &mut Registry,
    opener: AudioOpener,
) -> Result<(), RegistryError> {
    let service = Arc::new(Service::default());
    let functions: [(&str, &str, Function); 6] = [
        ("JfEPXVxhFqA", "sceAudioOutInit", |_, service, _| {
            let mut initialized = service.initialized.lock().map_err(poisoned)?;
            Ok(if std::mem::replace(&mut *initialized, true) {
                ALREADY_INIT
            } else {
                0
            })
        }),
        ("ekNvsT22rsY", "sceAudioOutOpen", open),
        ("s1--uE9mBFw", "sceAudioOutClose", |args, service, _| {
            with_port(args.integer(0), service, |slot| {
                Ok(slot.take().map_or(INVALID_PORT, |_| 0))
            })
        }),
        ("b+uAV89IlxE", "sceAudioOutSetVolume", set_volume),
        ("QOQtbeDqsT4", "sceAudioOutOutput", |args, service, _| {
            output(args, service, args.integer(0), args.integer(1).unwrap_or(0))
        }),
        ("w3PdaSTSwGE", "sceAudioOutOutputs", |args, service, _| {
            let (list, count) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
            let mut sent = 0;
            // each entry: the port handle (s32), padding, the buffer pointer
            for index in 0..u64::from(count as u32) {
                let mut entry = [[0u8; 8]; 2];
                args.read_memory(list + index * 16, entry.as_flattened_mut())?;
                let handle = u64::from_le_bytes(entry[0]) & 0xffff_ffff;
                sent = output(args, service, Some(handle), u64::from_le_bytes(entry[1]))?;
                if sent >= 0x8000_0000 {
                    break;
                }
            }
            Ok(sent)
        }),
    ];
    for (nid, name, function) in functions {
        let (service, opener) = (Arc::clone(&service), Arc::clone(&opener));
        registry.register(
            LIBRARY,
            nid,
            name,
            Arc::new(move |args| function(args, &service, &opener).map(Value::Integer)),
        )?;
    }
    Ok(())
}

/// Runs `action` on the slot a handle names, after the family's init and range checks.
fn with_port(
    handle: Option<u64>,
    service: &Service,
    action: impl FnOnce(&mut Option<Port>) -> Result<u64, RegistryError>,
) -> Result<u64, RegistryError> {
    if !*service.initialized.lock().map_err(poisoned)? {
        return Ok(NOT_INIT);
    }
    let handle = handle.unwrap_or(0) as u32 as usize;
    let Some(slot) = handle.checked_sub(1).and_then(|at| service.ports.get(at)) else {
        return Ok(INVALID_PORT);
    };
    action(&mut *slot.lock().map_err(poisoned)?)
}

fn open(args: &dyn Args, service: &Service, opener: &AudioOpener) -> Result<u64, RegistryError> {
    let word = |index| args.integer(index).unwrap_or(0) as u32;
    if !*service.initialized.lock().map_err(poisoned)? {
        return Ok(NOT_INIT);
    }
    if !matches!(word(1), 0..=4 | 126 | 127) {
        return Ok(INVALID_PORT_TYPE);
    }
    if word(4) != SAMPLE_RATE {
        return Ok(INVALID_SAMPLE_FREQ);
    }
    let frames = word(3) as usize;
    if frames == 0 || !frames.is_multiple_of(256) || frames > 2048 {
        return Ok(INVALID_SIZE);
    }
    let (format, attributes) = (Format::from_word(word(5) & 0xff), (word(5) >> 16) & 0xf);
    let Some(format) = format.filter(|_| attributes <= 2) else {
        return Ok(INVALID_FORMAT);
    };
    for (index, slot) in service.ports.iter().enumerate() {
        let mut slot = slot.lock().map_err(poisoned)?;
        if slot.is_none() {
            let sink = opener(SAMPLE_RATE)
                .map_err(|error| RegistryError::new(LIBRARY, "sceAudioOutOpen", error))?;
            *slot = Some(Port {
                format,
                frames,
                volume: [VOLUME_0DB; 8],
                sink,
            });
            return Ok(index as u64 + 1);
        }
    }
    Ok(PORT_FULL)
}

fn set_volume(args: &dyn Args, service: &Service, _: &AudioOpener) -> Result<u64, RegistryError> {
    let (flags, list) = (args.integer(1).unwrap_or(0), args.integer(2).unwrap_or(0));
    with_port(args.integer(0), service, |slot| {
        let Some(port) = slot.as_mut() else {
            return Ok(INVALID_PORT);
        };
        for channel in (0..port.format.channels()).filter(|bit| flags >> bit & 1 != 0) {
            let mut value = [0u8; 4];
            args.read_memory(list + channel as u64 * 4, &mut value)?;
            port.volume[channel] = i32::from_le_bytes(value);
        }
        Ok(0)
    })
}

fn output(
    args: &dyn Args,
    service: &Service,
    handle: Option<u64>,
    pointer: u64,
) -> Result<u64, RegistryError> {
    with_port(handle, service, |slot| {
        let Some(port) = slot.as_mut() else {
            return Ok(INVALID_PORT);
        };
        if pointer == 0 {
            return Ok(0);
        }
        let mut bytes = vec![0u8; port.frames * port.format.frame_bytes()];
        args.read_memory(pointer, &mut bytes)?;
        let stereo = to_stereo(port.format, &bytes, &port.volume);
        port.sink
            .play(&stereo)
            .map_err(|error| RegistryError::new(LIBRARY, "sceAudioOutOutput", error))?;
        Ok((port.frames * port.format.channels()) as u64)
    })
}
