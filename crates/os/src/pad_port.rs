//! libScePad with no controller routed to the guest yet: the port opens, and every read says so
//! (`connected` false, sticks centred, no buttons, identity orientation). The player's real pad
//! and keyboard reach the `front` window only; routing them to the guest is step X8, whose pad
//! family replaces this file. Settings a title makes on the port (motion sensor, tilt
//! correction, angular-velocity deadband, vibration, orientation reset) are kept per port.
//! `scePadInit`, `scePadOpen`, `scePadClose`, `scePadReadState`,
//! `scePadGetControllerInformation`, `scePadSetMotionSensorState`,
//! `scePadSetTiltCorrectionState`, `scePadSetAngularVelocityDeadbandState`,
//! `scePadSetVibration`, `scePadResetOrientation`.
//! reference-matched: shadPS4Plus `pad/pad.cpp:95-121` (the controller information of a pad that
//! is not connected: density 1, 1920 x 950, dead zones 1, standard port, count 1, connected
//! false), `:213-275` (open before init NOT_INITIALIZED; user -1 DEVICE_NO_HANDLE; a port type
//! other than standard 0 or remote control 16 DEVICE_NOT_CONNECTED; handle 1), `:433-441`
//! (reading the no-handle code INVALID_HANDLE), `pad.h:178-217` (`ScePadData`, 120 bytes;
//! the information block, 28 bytes), `pad_errors.h`.

use std::sync::{Arc, Mutex};

use crate::{Args, Registry, RegistryError, Value, startup_process_time};

const LIBRARY: &str = "libScePad";
const INVALID_HANDLE: u64 = 0x8092_0003;
const NOT_INITIALIZED: u64 = 0x8092_0005;
const NOT_CONNECTED: u64 = 0x8092_0007;
const NO_HANDLE: u64 = 0x8092_0008;
const HANDLE: u64 = 1;
const DATA_BYTES: usize = 120;
const INFORMATION_BYTES: usize = 28;
const STICK_CENTRE: u8 = 0x80;

#[derive(Default)]
struct Port {
    initialized: bool,
    open: bool,
    /// The settings by setter index, as the title last made them.
    settings: [u64; 5],
}

type State = Arc<Mutex<Port>>;
type Function = fn(&dyn Args, &mut Port) -> Result<u64, RegistryError>;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let state = State::default();
    let functions: [(&str, &str, Function); 10] = [
        ("hv1luiJrqQM", "scePadInit", |_, port| {
            port.initialized = true;
            Ok(0)
        }),
        ("xk0AcarP3V4", "scePadOpen", open),
        ("6ncge5+l5Qs", "scePadClose", |args, port| {
            Ok(opened(args, port).map_or(INVALID_HANDLE, |()| {
                port.open = false;
                0
            }))
        }),
        ("YndgXqQVV7c", "scePadReadState", read),
        ("gjP9-KQzoUk", "scePadGetControllerInformation", information),
        ("clVvL4ZDntw", "scePadSetMotionSensorState", |a, p| {
            set(a, p, 0)
        }),
        ("vDLMoJLde8I", "scePadSetTiltCorrectionState", |a, p| {
            set(a, p, 1)
        }),
        (
            "r44mAxdSG+U",
            "scePadSetAngularVelocityDeadbandState",
            |a, p| set(a, p, 2),
        ),
        ("yFVnOdGxvZY", "scePadSetVibration", |args, port| {
            // the two motor levels the parameter block names
            let mut motors = [0u8; 2];
            if opened(args, port).is_some() {
                args.read_memory(args.integer(1).unwrap_or(0), &mut motors)?;
                port.settings[3] = u64::from(u16::from_le_bytes(motors));
                return Ok(0);
            }
            Ok(INVALID_HANDLE)
        }),
        ("rIZnR6eSpvk", "scePadResetOrientation", |a, p| set(a, p, 4)),
    ];
    for (nid, name, function) in functions {
        let state = Arc::clone(&state);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            4,
            Arc::new(move |args| {
                let mut port = state
                    .lock()
                    .map_err(|_| RegistryError::new(LIBRARY, name, "lock poisoned"))?;
                function(args, &mut port).map(Value::Integer)
            }),
        )?;
    }
    Ok(())
}

fn opened(args: &dyn Args, port: &Port) -> Option<()> {
    (port.open && args.integer(0).unwrap_or(0) as u32 == HANDLE as u32).then_some(())
}

fn set(args: &dyn Args, port: &mut Port, setting: usize) -> Result<u64, RegistryError> {
    if opened(args, port).is_none() {
        return Ok(INVALID_HANDLE);
    }
    port.settings[setting] = args.integer(1).unwrap_or(0) & 0xff;
    Ok(0)
}

fn open(args: &dyn Args, port: &mut Port) -> Result<u64, RegistryError> {
    if !port.initialized {
        return Ok(NOT_INITIALIZED);
    }
    if args.integer(0).unwrap_or(0) as u32 == u32::MAX {
        return Ok(NO_HANDLE);
    }
    if !matches!(args.integer(1).unwrap_or(0) as u32, 0 | 16) {
        return Ok(NOT_CONNECTED);
    }
    port.open = true;
    Ok(HANDLE)
}

fn read(args: &dyn Args, port: &mut Port) -> Result<u64, RegistryError> {
    if opened(args, port).is_none() {
        return Ok(INVALID_HANDLE);
    }
    let mut data = [0u8; DATA_BYTES];
    data[4..8].fill(STICK_CENTRE);
    data[24..28].copy_from_slice(&1.0f32.to_le_bytes());
    data[80..88].copy_from_slice(&startup_process_time::process_micros().to_le_bytes());
    args.write_memory(args.integer(1).unwrap_or(0), &data)?;
    Ok(0)
}

fn information(args: &dyn Args, port: &mut Port) -> Result<u64, RegistryError> {
    if opened(args, port).is_none() {
        return Ok(INVALID_HANDLE);
    }
    let mut block = [0u8; INFORMATION_BYTES];
    block[..4].copy_from_slice(&1.0f32.to_le_bytes());
    block[4..6].copy_from_slice(&1920u16.to_le_bytes());
    block[6..8].copy_from_slice(&950u16.to_le_bytes());
    (block[8], block[9], block[11]) = (1, 1, 1);
    args.write_memory(args.integer(1).unwrap_or(0), &block)?;
    Ok(0)
}
