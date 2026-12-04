use crate::constants::{
    CENTRE, DUALSENSE_EDGE, FIRMWARE_REPORT, FIRMWARE_VERSION_AT, FIRMWARE_VIBRATION_V2,
    REPORT_DEAD_ZONE,
};
use crate::model::Button;

pub const VENDOR: u16 = 0x054c;
pub const DS4: u8 = 4;
pub const DS5: u8 = 5;
pub const USB: u8 = 1;
pub const BLUETOOTH: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub buttons: u32,
    pub axes: crate::model::Axes,
    /// The sensors, from a full report.
    pub motion: Option<crate::model::Motion>,
}

pub fn model(vendor: u16, product: u16) -> u8 {
    if vendor != VENDOR {
        return 0;
    }
    match product {
        0x0ce6 | 0x0df2 => DS5,
        0x05c4 | 0x09cc => DS4,
        _ => 0,
    }
}

pub fn transport(model: u8, input_len: u16, output_len: u16) -> u8 {
    if input_len == 78 && output_len == 78 {
        return BLUETOOTH;
    }
    if input_len == 64
        && ((model == DS5 && matches!(output_len, 48 | 63)) || (model == DS4 && output_len == 32))
    {
        return USB;
    }
    0
}

pub fn decode(model: u8, transport: u8, report: &[u8]) -> Option<State> {
    if report.is_empty() || !matches!(model, DS4 | DS5) {
        return None;
    }
    let (data, button_offset) = match transport {
        USB if report.len() == 64 && report[0] == 1 => {
            (&report[1..], if model == DS5 { 7 } else { 4 })
        }
        // The short Bluetooth report: sticks, buttons, triggers; no sensors.
        BLUETOOTH if report[0] == 1 && report.len() >= 10 => (&report[1..], 4),
        BLUETOOTH if report.len() == 78 && report[0] == if model == DS5 { 0x31 } else { 0x11 } => {
            let expected = u32::from_le_bytes(report[74..78].try_into().ok()?);
            if crc(0xa1, &report[..74]) != expected {
                return None;
            }
            (
                &report[if model == DS5 { 2 } else { 3 }..],
                if model == DS5 { 7 } else { 4 },
            )
        }
        _ => return None,
    };
    let face = *data.get(button_offset)?;
    let extra = *data.get(button_offset + 1)?;
    let system = data.get(button_offset + 2).copied().unwrap_or(0);
    let mut buttons = 0u32;
    let mut set = |condition: bool, bit: u32| {
        if condition {
            buttons |= 1 << bit;
        }
    };
    set(face & 0x20 != 0, bit(Button::Cross));
    set(face & 0x40 != 0, bit(Button::Circle));
    set(face & 0x10 != 0, bit(Button::Square));
    set(face & 0x80 != 0, bit(Button::Triangle));
    set(extra & 1 != 0, bit(Button::L1));
    set(extra & 2 != 0, bit(Button::R1));
    set(extra & 4 != 0, bit(Button::L2));
    set(extra & 8 != 0, bit(Button::R2));
    set(extra & 0x10 != 0, bit(Button::Create));
    set(extra & 0x20 != 0, bit(Button::Options));
    set(extra & 0x40 != 0, bit(Button::L3));
    set(extra & 0x80 != 0, bit(Button::R3));
    // The third button byte holds PS and the touch pad's click in every report form (nxrs
    // `sony.rs` reads PS from it in each; SDL's simple-report handler reads both).
    set(system & 1 != 0, bit(Button::Ps));
    set(system & 2 != 0, bit(Button::Touchpad));
    let hat = face & 15;
    set(matches!(hat, 7 | 0 | 1), bit(Button::Up));
    set(matches!(hat, 3..=5), bit(Button::Down));
    set(matches!(hat, 5..=7), bit(Button::Left));
    set(matches!(hat, 1..=3), bit(Button::Right));
    // The sticks lead every report; the triggers sit before the buttons on a DualSense's full
    // report and after them everywhere else.
    let at = |index: usize| data.get(index).copied().unwrap_or(0);
    let stick = |index: usize| stick(at(index));
    let triggers = if button_offset == 7 { 4 } else { 7 };
    let axes = crate::model::Axes {
        left: (stick(0), stick(1)),
        right: (stick(2), stick(3)),
        l2: at(triggers),
        r2: at(triggers + 1),
    };
    // Only the full reports carry the sensors.
    let short = transport == BLUETOOTH && report[0] == 1;
    let motion = (!short)
        .then(|| super::sony_motion::motion(model, data))
        .flatten();
    Some(State {
        buttons,
        axes,
        motion,
    })
}

/// A stick byte with nxrs's dead zone: near the centre reads as the centre.
fn stick(value: u8) -> u8 {
    if value.abs_diff(CENTRE) <= REPORT_DEAD_ZONE {
        CENTRE
    } else {
        value
    }
}

/// Whether a DualSense's motors take "compatible vibration 2", from its firmware feature report
/// (`FIRMWARE_REPORT`); a pad whose report is missing or short is taken to, as nxrs and SDL do.
pub fn vibration_v2(product: u16, firmware: Option<&[u8]>) -> bool {
    if product == DUALSENSE_EDGE {
        return true;
    }
    match firmware {
        Some(report) if report.len() > FIRMWARE_VERSION_AT + 1 && report[0] == FIRMWARE_REPORT => {
            let at = FIRMWARE_VERSION_AT;
            u16::from_le_bytes([report[at], report[at + 1]]) >= FIRMWARE_VIBRATION_V2
        }
        _ => true,
    }
}

pub fn crc(seed: u8, bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in std::iter::once(&seed).chain(bytes) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0u32.wrapping_sub(crc & 1) & 0xedb8_8320);
        }
    }
    !crc
}

pub const fn bit(button: Button) -> u32 {
    button as u32
}

pub const BUTTONS: [Button; 18] = [
    Button::Cross,
    Button::Circle,
    Button::Square,
    Button::Triangle,
    Button::L1,
    Button::R1,
    Button::L2,
    Button::R2,
    Button::Create,
    Button::Options,
    Button::L3,
    Button::R3,
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
    Button::Ps,
    Button::Touchpad,
];
