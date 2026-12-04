//! Pad input reports built byte by byte from SDL's packet layouts, not from psxrs's parser:
//! `SDL_hidapi_ps5.c` (`PS5StatePacket_t`, `PS5SimpleStatePacket_t`, report ids 0x01 and 0x31,
//! Bluetooth state at byte 2) and `SDL_hidapi_ps4.c` (`PS4StatePacket_t`, report ids 0x01 and
//! 0x11, Bluetooth state at byte 3), SDL3 as vendored in `KytyPS5-GTAV/3rdparty/SDL3`. The
//! button bytes are SDL's `rgucButtonsHatAndCounter` / `rgucButtonsAndHat`: byte 0 the hat (low
//! nibble, 8 released) and square 0x10, cross 0x20, circle 0x40, triangle 0x80; byte 1 L1 1,
//! R1 2, L2 4, R2 8, create 0x10, options 0x20, L3 0x40, R3 0x80; byte 2 PS 1, touch pad 2.
//! XInput states follow `XINPUT_GAMEPAD` (`Xinput.h`).

use input::formats::sony::{self, BLUETOOTH, DS4, DS5, USB};

/// What a pad holds, in SDL's terms.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub buttons: [u8; 3],
    pub sticks: [u8; 4],
    pub triggers: [u8; 2],
    /// Gyro x, y, z then accelerometer x, y, z, raw (`rgucGyroX`.. `rgucAccelZ`): full reports
    /// only.
    pub sensors: [i16; 6],
}

pub const HAT_RELEASED: u8 = 8;

impl Default for Held {
    fn default() -> Self {
        Self {
            buttons: [HAT_RELEASED, 0, 0],
            sticks: [128; 4],
            triggers: [0; 2],
            sensors: [0; 6],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Form {
    Ds5Usb,
    Ds5Bluetooth,
    Ds5Short,
    Ds4Usb,
    Ds4Bluetooth,
    Ds4Short,
}

pub const FORMS: [Form; 6] = [
    Form::Ds5Usb,
    Form::Ds5Bluetooth,
    Form::Ds5Short,
    Form::Ds4Usb,
    Form::Ds4Bluetooth,
    Form::Ds4Short,
];

/// Where the state starts, its length, the report id, and whether the triggers come before the
/// buttons (the DualSense's full state) or after them.
fn shape(form: Form) -> (u8, u8, u8, usize, usize, bool) {
    match form {
        Form::Ds5Usb => (DS5, USB, 0x01, 1, 64, true),
        Form::Ds5Bluetooth => (DS5, BLUETOOTH, 0x31, 2, 78, true),
        Form::Ds5Short => (DS5, BLUETOOTH, 0x01, 1, 10, false),
        Form::Ds4Usb => (DS4, USB, 0x01, 1, 64, false),
        Form::Ds4Bluetooth => (DS4, BLUETOOTH, 0x11, 3, 78, false),
        Form::Ds4Short => (DS4, BLUETOOTH, 0x01, 1, 10, false),
    }
}

/// The model, the transport and the report's bytes for `held`.
pub fn report(form: Form, held: &Held) -> (u8, u8, Vec<u8>) {
    let (model, transport, id, start, length, triggers_first) = shape(form);
    let mut bytes = vec![0u8; length];
    bytes[0] = id;
    if id == 0x31 {
        // The DualSense's Bluetooth tag byte (sequence in the high nibble).
        bytes[1] = 0x10;
    }
    let state = &mut bytes[start..];
    state[..4].copy_from_slice(&held.sticks);
    // PS5StatePacket_t: triggers at 4 and 5, a counter at 6, the buttons from 7.
    // PS4StatePacket_t and the simple packets: the buttons at 4, the triggers at 7 and 8.
    let (buttons, triggers) = if triggers_first { (7, 4) } else { (4, 7) };
    state[buttons..buttons + 3].copy_from_slice(&held.buttons);
    state[triggers..triggers + 2].copy_from_slice(&held.triggers);
    if length != 10 {
        // PS5StatePacket_t: rgucGyroX at 15, rgucAccelX at 21; PS4StatePacket_t: 12 and 18.
        // Gyro then accelerometer are contiguous: six 16-bit words from the gyro.
        let gyro = if model == DS5 { 15 } else { 12 };
        for (index, word) in held.sensors.iter().enumerate() {
            let at = gyro + 2 * index;
            state[at..at + 2].copy_from_slice(&word.to_le_bytes());
        }
    }
    if length == 78 {
        let signature = sony::crc(0xa1, &bytes[..74]);
        bytes[74..].copy_from_slice(&signature.to_le_bytes());
    }
    (model, transport, bytes)
}

/// The XInput button masks (`XINPUT_GAMEPAD_*`).
pub mod xinput_mask {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const LEFT_THUMB: u16 = 0x0040;
    pub const RIGHT_THUMB: u16 = 0x0080;
    pub const LEFT_SHOULDER: u16 = 0x0100;
    pub const RIGHT_SHOULDER: u16 = 0x0200;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;
}
