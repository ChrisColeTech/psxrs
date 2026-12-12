//! `libScePad` over the shared pad (`pad.rs`): one standard port, handle 1. This file holds
//! the port and its reads; `outputs.rs` the calls that set something.
//! reference-matched: shadPS4Plus `pad/pad.cpp` (`:259-275` open's checks in order, `:162-171`
//! the handle query, `:303-431` read, `:433-470` read-state, `:95-121` the controller
//! information) and `pad_errors.h`. Where the reference answers success for a handle that was
//! never opened, this answers `INVALID_HANDLE`, as its own light-bar and orientation calls do.

use std::sync::{Arc, Mutex};

use super::data::{DATA_BYTES, data, information};
use super::read_trace::ReadTrace;
use super::{HISTORY, PadInput};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libScePad";
pub(crate) const INVALID_ARG: u64 = 0x8092_0001;
pub(crate) const INVALID_HANDLE: u64 = 0x8092_0003;
const NOT_INITIALIZED: u64 = 0x8092_0005;
const NOT_CONNECTED: u64 = 0x8092_0007;
const NO_HANDLE: u64 = 0x8092_0008;
pub(super) const HANDLE: u32 = 1;
const NO_USER: u32 = u32::MAX;
/// Port types that open: the standard pad and the remote control.
const PORT_TYPES: [u32; 2] = [0, 16];

#[derive(Default)]
pub(crate) struct Port {
    initialized: bool,
    open: bool,
    trace: Option<Box<ReadTrace>>,
    /// Motion sensor, tilt correction, angular-velocity deadband: as the title last set them.
    pub settings: [bool; 3],
}

pub(crate) struct Pad {
    pub input: Arc<PadInput>,
    port: Mutex<Port>,
}

pub(crate) type Function = fn(&dyn Args, &Pad, &mut Port) -> Result<u64, RegistryError>;

pub(crate) fn word(args: &dyn Args, index: usize) -> u32 {
    args.integer(index).unwrap_or(0) as u32
}

pub(crate) fn opened(args: &dyn Args, port: &Port) -> bool {
    port.open && word(args, 0) == HANDLE
}

/// Whether `scePadInit` has been called.
pub(crate) fn initialized(port: &Port) -> bool {
    port.initialized
}

fn open(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !port.initialized {
        return Ok(NOT_INITIALIZED);
    }
    if word(args, 0) == NO_USER {
        return Ok(NO_HANDLE);
    }
    if !PORT_TYPES.contains(&word(args, 1)) {
        return Ok(NOT_CONNECTED);
    }
    port.open = true;
    // opening resets the light bar to the pad's own colour
    pad.input.set_output(|output| output.light_bar = None);
    Ok(u64::from(HANDLE))
}

fn handle(args: &dyn Args, _: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !port.initialized {
        return Ok(NOT_INITIALIZED);
    }
    if word(args, 0) == NO_USER || !port.open {
        return Ok(NO_HANDLE);
    }
    Ok(u64::from(HANDLE))
}

/// `scePadRead(handle, data, count)`: the samples since the last read, oldest first.
fn read(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let (pointer, count) = (args.integer(1).unwrap_or(0), word(args, 2) as usize);
    if pointer == 0 || count == 0 || count > HISTORY {
        return Ok(INVALID_ARG);
    }
    let samples = pad.input.drain(count);
    for (index, sample) in samples.iter().enumerate() {
        let bytes = data(sample);
        args.write_memory(pointer + (index * DATA_BYTES) as u64, &bytes)?;
        if let Some(trace) = &mut port.trace {
            trace.written(Some(count), index, samples.len(), &bytes);
        }
    }
    Ok(samples.len() as u64)
}

fn read_state(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let pointer = args.integer(1).unwrap_or(0);
    if pointer == 0 {
        return Ok(INVALID_ARG);
    }
    let bytes = data(&pad.input.sample());
    args.write_memory(pointer, &bytes)?;
    if let Some(trace) = &mut port.trace {
        trace.written(None, 0, 1, &bytes);
    }
    Ok(0)
}

fn controller(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let pointer = args.integer(1).unwrap_or(0);
    if pointer == 0 {
        return Ok(INVALID_ARG);
    }
    args.write_memory(pointer, &information(pad.input.sample().connected))?;
    Ok(0)
}

const FUNCTIONS: [(&str, &str, Function); 7] = [
    ("hv1luiJrqQM", "scePadInit", |_, _, port| {
        port.initialized = true;
        Ok(0)
    }),
    ("xk0AcarP3V4", "scePadOpen", open),
    ("u1GRHp+oWoY", "scePadGetHandle", handle),
    ("6ncge5+l5Qs", "scePadClose", |args, _, port| {
        if !opened(args, port) {
            return Ok(INVALID_HANDLE);
        }
        port.open = false;
        Ok(0)
    }),
    ("q1cHNfGycLI", "scePadRead", read),
    ("YndgXqQVV7c", "scePadReadState", read_state),
    ("gjP9-KQzoUk", "scePadGetControllerInformation", controller),
];

/// Registers `libScePad` over the pad the host's input writes.
pub fn register_pad(registry: &mut Registry, input: Arc<PadInput>) -> Result<(), RegistryError> {
    let pad = Arc::new(Pad {
        input,
        port: Mutex::new(Port {
            trace: ReadTrace::configured(),
            ..Port::default()
        }),
    });
    let functions = FUNCTIONS.into_iter().chain(super::outputs::FUNCTIONS);
    let modes = [
        crate::ps5_hle::VIBRATION_MODE,
        crate::ps5_hle::REMOTE_CONTROLLER,
        crate::ps5_hle::SET_EFFECT,
        crate::ps5_hle::EFFECT_STATE,
    ];
    let functions = functions.chain(modes);
    for (nid, name, function) in functions {
        let pad = Arc::clone(&pad);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            4,
            Arc::new(move |args| {
                let mut port = pad
                    .port
                    .lock()
                    .map_err(|_| RegistryError::new(LIBRARY, name, "lock poisoned"))?;
                function(args, &pad, &mut port).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}
