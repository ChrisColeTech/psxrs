//! The motion sensors of a full DualSense or DualShock 4 report, as nxrs reads them
//! (`input/sony.rs`, `input`: gyro then accelerometer, 16-bit little-endian, at state bytes 15
//! and 21 on a DualSense, 12 and 18 on a DualShock 4; 1024 a degree a second, 8192 a G). The
//! offsets and scales are SDL's too (`SDL_hidapi_ps5.c` `PS5StatePacket_t`, `GYRO_RES_PER_DEGREE`,
//! `ACCEL_RES_PER_G`; `SDL_hidapi_ps4.c` `PS4StatePacket_t`). The axes stay the pad's own: SDL
//! passes them through unchanged, and shadPS4 hands SDL's to the guest as they are.

use super::sony::DS5;
use crate::model::Motion;

const GYRO_PER_DEGREE: f32 = 1024.0;
const ACCEL_PER_G: f32 = 8192.0;
/// Where gyro and accelerometer start in a full report's state, by model.
const DUALSENSE_SENSORS: (usize, usize) = (15, 21);
const DUALSHOCK_SENSORS: (usize, usize) = (12, 18);

/// The sensors in a full report's state bytes (after the report id and any Bluetooth header);
/// None when the report is too short to hold them.
pub fn motion(model: u8, state: &[u8]) -> Option<Motion> {
    let (gyro, accel) = if model == DS5 {
        DUALSENSE_SENSORS
    } else {
        DUALSHOCK_SENSORS
    };
    let word = |at: usize| -> Option<f32> {
        let bytes = state.get(at..at + 2)?;
        Some(f32::from(i16::from_le_bytes([bytes[0], bytes[1]])))
    };
    let radians = std::f32::consts::PI / 180.0;
    let mut motion = Motion::default();
    for axis in 0..3 {
        motion.angular_velocity[axis] = word(gyro + 2 * axis)? / GYRO_PER_DEGREE * radians;
        motion.acceleration[axis] = word(accel + 2 * axis)? / ACCEL_PER_G;
    }
    Some(motion)
}
