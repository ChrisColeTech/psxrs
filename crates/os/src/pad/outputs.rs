//! `libScePad`'s calls that set something on the pad: the two motors, the light bar, and the
//! motion settings. reference-matched: shadPS4Plus `pad/pad.cpp:537-545` and `:613-629` (the
//! light bar: a colour with every part under 13 is refused), `:690-699` (vibration: large
//! motor then small), `:558-566` (the handle check of the orientation reset).

use super::port::{Function, INVALID_ARG, INVALID_HANDLE, Pad, Port, opened, word};
use crate::{Args, RegistryError};

const INVALID_LIGHTBAR_SETTING: u64 = 0x8092_0006;
/// A light-bar colour with every part below this is refused.
const LIGHT_FLOOR: u8 = 0xd;

/// `scePadSetVibration(handle, {large, small})`.
fn vibration(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let pointer = args.integer(1).unwrap_or(0);
    let mut motors = [0u8; 2];
    if pointer == 0 || args.read_memory(pointer, &mut motors).is_err() {
        return Ok(INVALID_ARG);
    }
    pad.input.set_output(|output| {
        (output.large_motor, output.small_motor) = (motors[0], motors[1]);
    });
    Ok(0)
}

/// `scePadSetLightBar(handle, {r, g, b})`.
fn light_bar(args: &dyn Args, pad: &Pad, port: &mut Port) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    let pointer = args.integer(1).unwrap_or(0);
    let mut colour = [0u8; 3];
    if pointer == 0 || args.read_memory(pointer, &mut colour).is_err() {
        return Ok(INVALID_ARG);
    }
    if colour.iter().all(|part| *part < LIGHT_FLOOR) {
        return Ok(INVALID_LIGHTBAR_SETTING);
    }
    pad.input
        .set_output(|output| output.light_bar = Some(colour));
    Ok(0)
}

fn setting(args: &dyn Args, port: &mut Port, index: usize) -> Result<u64, RegistryError> {
    if !opened(args, port) {
        return Ok(INVALID_HANDLE);
    }
    port.settings[index] = word(args, 1) & 0xff != 0;
    Ok(0)
}

pub(crate) const FUNCTIONS: [(&str, &str, Function); 7] = [
    ("yFVnOdGxvZY", "scePadSetVibration", vibration),
    ("RR4novUEENY", "scePadSetLightBar", light_bar),
    ("DscD1i9HX1w", "scePadResetLightBar", |args, pad, port| {
        if !opened(args, port) {
            return Ok(INVALID_HANDLE);
        }
        pad.input.set_output(|output| output.light_bar = None);
        Ok(0)
    }),
    ("clVvL4ZDntw", "scePadSetMotionSensorState", |a, _, p| {
        setting(a, p, 0)
    }),
    ("vDLMoJLde8I", "scePadSetTiltCorrectionState", |a, _, p| {
        setting(a, p, 1)
    }),
    (
        "r44mAxdSG+U",
        "scePadSetAngularVelocityDeadbandState",
        |a, _, p| setting(a, p, 2),
    ),
    // The orientation integrated from the sensors starts again from the identity.
    (
        "rIZnR6eSpvk",
        "scePadResetOrientation",
        |args, pad, port| {
            if !opened(args, port) {
                return Ok(INVALID_HANDLE);
            }
            pad.input.reset_orientation();
            Ok(0)
        },
    ),
];
