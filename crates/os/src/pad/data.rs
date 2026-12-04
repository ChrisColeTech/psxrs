//! `libScePad`'s guest structures as bytes: `ScePadData` (120 bytes) and the controller
//! information (28 bytes). Layouts and the fixed values are reference-matched: shadPS4Plus
//! `pad/pad.h:178-217` and `pad/pad.cpp:95-121` (touch pad 1920 x 950 at density 1, dead
//! zones 1, standard connection, one pad).

use super::PadSample;

pub(crate) const DATA_BYTES: usize = 120;
pub(crate) const INFORMATION_BYTES: usize = 28;
/// The touch pad's resolution as the controller information reports it.
pub const TOUCH_WIDTH: u16 = 1920;
pub const TOUCH_HEIGHT: u16 = 950;

const STICKS: usize = 4;
const TRIGGERS: usize = 8;
/// The orientation quaternion (x, y, z, w), then the acceleration and the angular velocity
/// (x, y, z each): ten floats (shadPS4Plus `pad/pad.h` `OrbisPadData`).
const ORIENTATION: usize = 12;
const TOUCH_COUNT: usize = 52;
const TOUCH_FIRST: usize = 60;
const CONNECTED: usize = 76;
const TIMESTAMP: usize = 80;
const CONNECTED_COUNT: usize = 104;

/// One sample as `ScePadData`. With no sensor reading (no pad with sensors, the keyboard, the
/// control pipe) the motion fields are those of a pad lying still: identity orientation, no
/// acceleration, no turn.
pub(crate) fn data(sample: &PadSample) -> [u8; DATA_BYTES] {
    let mut bytes = [0u8; DATA_BYTES];
    bytes[..4].copy_from_slice(&sample.buttons.to_le_bytes());
    let axes = sample.axes;
    bytes[STICKS..STICKS + 4].copy_from_slice(&[
        axes.left.0,
        axes.left.1,
        axes.right.0,
        axes.right.1,
    ]);
    let (l2, r2) = sample.triggers();
    bytes[TRIGGERS..TRIGGERS + 2].copy_from_slice(&[l2, r2]);
    let motion = sample.motion;
    let floats = motion.orientation.iter();
    let floats = floats
        .chain(&motion.acceleration)
        .chain(&motion.angular_velocity);
    for (index, value) in floats.enumerate() {
        let at = ORIENTATION + 4 * index;
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    if let Some((id, x, y)) = sample.touch {
        bytes[TOUCH_COUNT] = 1;
        bytes[TOUCH_FIRST..TOUCH_FIRST + 2].copy_from_slice(&x.to_le_bytes());
        bytes[TOUCH_FIRST + 2..TOUCH_FIRST + 4].copy_from_slice(&y.to_le_bytes());
        bytes[TOUCH_FIRST + 4] = id;
    }
    bytes[CONNECTED] = u8::from(sample.connected);
    bytes[TIMESTAMP..TIMESTAMP + 8].copy_from_slice(&sample.micros.to_le_bytes());
    bytes[CONNECTED_COUNT] = 1;
    bytes
}

/// The controller information of the one standard pad.
pub(crate) fn information(connected: bool) -> [u8; INFORMATION_BYTES] {
    let mut bytes = [0u8; INFORMATION_BYTES];
    bytes[..4].copy_from_slice(&1.0f32.to_le_bytes());
    bytes[4..6].copy_from_slice(&TOUCH_WIDTH.to_le_bytes());
    bytes[6..8].copy_from_slice(&TOUCH_HEIGHT.to_le_bytes());
    // dead zones (left, right), connection type standard (0), connected count
    (bytes[8], bytes[9], bytes[10], bytes[11]) = (1, 1, 0, 1);
    bytes[12] = u8::from(connected);
    // device class standard (0) at 16; eight reserved bytes
    bytes
}
