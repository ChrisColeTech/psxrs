//! Ports: `Create`, `Destroy`, `SetAttributes` and `GetState`.
//!
//! - `Create(context, param, *handle)`: the 0x40-byte param (type at 0, data format at 4,
//!   rate at 8, user at 0x10); a MAIN format the console refuses also stores handle -1; the
//!   context and the user must exist; an object is mono at 48 kHz within the context's
//!   object count; ports past the context's count are PORT_FULL (rps5e). A bed at another
//!   rate stops by name: the mix is 48 kHz and nothing resamples.
//! - `SetAttributes(port, list, count)`: entries {id, value, size}; PCM (0: a pointer to the
//!   grain), gain (1: a float per channel, finite and not negative, a longer array's first
//!   ones) and ambisonics (8: objects only) each once a call; an object's gain and
//!   ambisonics hold from its PCM to the next advance (rps5e). Other ids (positions, spread)
//!   are taken and said once: the stereo mix centres objects.
//! - `GetState(port, *state)`: output 1, the channels, volume -1 (127 for the pad speaker).

use super::attributes::{self, Entry};
use super::format::{self, CHANNELS_MAX, RATE, Route};
use super::mix::PLAIN;
use super::state::Port;
use super::{
    AudioOut2, INVALID_PARAM, INVALID_POINTER, INVALID_PORT, MEMORY_FAULT, PORT_FULL, arg, read,
    u32_at, u64_at, write,
};
use crate::{Args, RegistryError};

const PARAM_BYTES: usize = 0x40;
const ENTRY_BYTES: u64 = 0x18;
const VALUE_MAX: u64 = 64;
const STATE_BYTES: usize = 0x40;

impl AudioOut2 {
    pub(super) fn port_create(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAudioOut2PortCreate";
        let (context, out) = (arg(args, 0), arg(args, 2));
        let Some(param) = read(args, arg(args, 1), PARAM_BYTES).filter(|_| out != 0) else {
            return Ok(INVALID_POINTER);
        };
        let kind = u16::from_le_bytes([param[0], param[1]]);
        let (data_format, rate, user) =
            (u32_at(&param, 4), u32_at(&param, 8), u64_at(&param, 0x10));
        let route = match format::route(kind) {
            Ok(route) => route,
            Err(code) => return Ok(code),
        };
        let layout = match format::layout(kind, data_format) {
            Ok(layout) => layout,
            Err(code) => {
                write(args, out, &u64::MAX.to_le_bytes());
                return Ok(code);
            }
        };
        let mut state = self.lock(NAME)?;
        let Some(owner) = state.context(context) else {
            return Ok(INVALID_PARAM);
        };
        let (max_ports, max_objects) = (owner.max_ports as usize, owner.max_objects as usize);
        let object = route == Route::Object;
        if object && (layout.channels != 1 || rate != RATE || max_objects == 0) {
            return Ok(INVALID_PARAM);
        }
        if !state.users.contains(&user) {
            return Ok(INVALID_PARAM);
        }
        let mine = state.ports.iter().filter(|port| port.context == context);
        let objects = mine
            .clone()
            .filter(|port| port.route == Route::Object)
            .count();
        if mine.count() >= max_ports || (object && objects >= max_objects) {
            return Ok(PORT_FULL);
        }
        if rate != RATE {
            let detail = format!("a {rate} Hz port: the mix is {RATE} Hz and nothing resamples");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
        }
        let handle = state.next_port.max(1);
        if !write(args, out, &handle.to_le_bytes()) {
            return Ok(INVALID_POINTER);
        }
        state.next_port = handle + 1;
        state.ports.push(Port {
            handle,
            context,
            user,
            port_type: kind,
            route,
            layout,
            gains: [1.0; CHANNELS_MAX],
            ambisonics: PLAIN,
            locked: false,
            playing: Vec::new(),
            pending: Default::default(),
            last_address: 0,
            repeat: false,
        });
        Ok(0)
    }

    pub(super) fn port_destroy(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let handle = arg(args, 0);
        let mut state = self.lock("sceAudioOut2PortDestroy")?;
        let Some(index) = state.ports.iter().position(|port| port.handle == handle) else {
            return Ok(INVALID_PORT);
        };
        state.ports.remove(index);
        Ok(0)
    }

    pub(super) fn port_state(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (handle, out) = (arg(args, 0), arg(args, 1));
        let mut state = self.lock("sceAudioOut2PortGetState")?;
        let Some(port) = state.port(handle) else {
            return Ok(INVALID_PORT);
        };
        let volume: i16 = if format::is_pad_speaker(port.port_type) {
            127
        } else {
            -1
        };
        let mut record = [0u8; STATE_BYTES];
        record[0..2].copy_from_slice(&1u16.to_le_bytes());
        record[2] = port.layout.channels as u8;
        record[4..6].copy_from_slice(&volume.to_le_bytes());
        Ok(if write(args, out, &record) {
            0
        } else {
            INVALID_POINTER
        })
    }

    pub(super) fn port_attributes(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (handle, list, count) = (arg(args, 0), arg(args, 1), arg(args, 2) as u32);
        if count != 0 && list == 0 {
            return Ok(INVALID_PARAM);
        }
        let mut entries = Vec::new();
        for index in 0..u64::from(count) {
            let Some(raw) = read(args, list + index * ENTRY_BYTES, ENTRY_BYTES as usize) else {
                return Ok(MEMORY_FAULT);
            };
            let (value, size) = (u64_at(&raw, 8), u64_at(&raw, 0x10));
            let length = if value == 0 {
                0
            } else {
                size.min(VALUE_MAX) as usize
            };
            let Some(bytes) = read(args, value, length).or((length == 0).then(Vec::new)) else {
                return Ok(MEMORY_FAULT);
            };
            entries.push(Entry {
                id: u32_at(&raw, 0),
                value,
                size,
                bytes,
            });
        }
        let mut state = self.lock("sceAudioOut2PortSetAttributes")?;
        let Some(context) = state.port(handle).map(|port| port.context) else {
            return Ok(INVALID_PORT);
        };
        let frames = state
            .context(context)
            .map_or(0, |owner| owner.frames as usize);
        for entry in entries.iter().filter(|entry| !attributes::used(entry.id)) {
            if !state.unused_said.contains(&entry.id) {
                state.unused_said.push(entry.id);
                eprintln!(
                    "audio out2: port attribute {:#x} ({} bytes) taken; the stereo mix does \
                     not use it",
                    entry.id, entry.size
                );
            }
        }
        let Some(port) = state.port(handle) else {
            return Ok(INVALID_PORT);
        };
        attributes::apply(port, &entries, frames, args)
    }
}
