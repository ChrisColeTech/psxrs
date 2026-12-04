//! The output report that drives a DualSense's or DualShock 4's motors and light bar, over USB
//! or Bluetooth (where the report is signed with the CRC the pads check).

use super::sony::{BLUETOOTH, DS4, DS5, USB, crc};
use crate::model::Output;

const BLUETOOTH_BYTES: usize = 78;
const DS5_USB_BYTES: usize = 48;
const DS4_USB_BYTES: usize = 32;
/// The seed of the CRC over an output report.
const OUTPUT_SEED: u8 = 0xa2;
/// DualSense flags: the motors are driven as plain motors; the light bar's colour is set.
const DS5_MOTORS: u8 = 0x03;
const DS5_LIGHT: u8 = 0x04;
/// DualSense second flags: motor emulation (firmware 2.21 on), the light bar's setup byte.
const DS5_MOTORS_V2: u8 = 0x04;
const DS5_LIGHT_SETUP: u8 = 0x02;
/// The setup value that hands the light bar back to the pad.
const DS5_LIGHT_RELEASE: u8 = 0x02;
/// DualShock 4 flags: the motors, and the light bar with its flash timing.
const DS4_MOTORS: u8 = 0x01;
const DS4_LIGHT: u8 = 0x06;

/// One output report for `output`, or None for a model or transport that has none. `sequence`
/// numbers a DualSense's Bluetooth reports; `v2`: its firmware takes "compatible vibration 2"
/// (`sony::vibration_v2`).
pub fn report(
    model: u8,
    transport: u8,
    sequence: u8,
    output: &Output,
    v2: bool,
) -> Option<Vec<u8>> {
    let (length, start) = match (model, transport) {
        (DS4 | DS5, BLUETOOTH) => (BLUETOOTH_BYTES, 3),
        (DS5, USB) => (DS5_USB_BYTES, 1),
        (DS4, USB) => (DS4_USB_BYTES, 1),
        _ => return None,
    };
    let mut bytes = vec![0u8; length];
    if model == DS5 {
        bytes[0] = if transport == BLUETOOTH { 0x31 } else { 0x02 };
        if transport == BLUETOOTH {
            bytes[1] = (sequence & 15) << 4;
            bytes[2] = 0x10;
        }
        let body = &mut bytes[start..];
        body[0] = DS5_MOTORS;
        body[2] = output.small_motor;
        body[3] = output.large_motor;
        if v2 {
            body[38] = DS5_MOTORS_V2;
        }
        match output.light_bar {
            Some(colour) => {
                body[1] = DS5_LIGHT;
                body[44..47].copy_from_slice(&colour);
            }
            None => {
                body[38] |= DS5_LIGHT_SETUP;
                body[41] = DS5_LIGHT_RELEASE;
            }
        }
    } else {
        bytes[0] = if transport == BLUETOOTH { 0x11 } else { 0x05 };
        if transport == BLUETOOTH {
            bytes[1] = 0xc4;
        }
        let body = &mut bytes[start..];
        body[0] = DS4_MOTORS;
        body[3] = output.small_motor;
        body[4] = output.large_motor;
        if let Some(colour) = output.light_bar {
            body[0] |= DS4_LIGHT;
            body[5..8].copy_from_slice(&colour);
        }
    }
    if transport == BLUETOOTH {
        let signature = crc(OUTPUT_SEED, &bytes[..BLUETOOTH_BYTES - 4]);
        bytes[BLUETOOTH_BYTES - 4..].copy_from_slice(&signature.to_le_bytes());
    }
    Some(bytes)
}
