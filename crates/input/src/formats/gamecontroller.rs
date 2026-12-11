//! A GameController gamepad's buttons and sticks in the pad grammar (docs/13 §4.3), as the macOS
//! adapter reports them through `psxrs_input.h` and `services/platform/macos.rs` re-exposes them.
//! Pure: the mapping takes the adapter's raw bits and floats and returns the model's PlayStation
//! buttons and axes, so it tests without any Obj-C.

use crate::formats::sony::bit;
use crate::model::{Axes, Button};

/// One button bit, in the adapter's `PSXRS_GC_*` order (`psxrs_input.h`).
pub const A: u32 = 1 << 0;
pub const B: u32 = 1 << 1;
pub const X: u32 = 1 << 2;
pub const Y: u32 = 1 << 3;
pub const L1: u32 = 1 << 4;
pub const R1: u32 = 1 << 5;
pub const L2: u32 = 1 << 6;
pub const R2: u32 = 1 << 7;
pub const L3: u32 = 1 << 8;
pub const R3: u32 = 1 << 9;
pub const OPTIONS: u32 = 1 << 10;
pub const MENU: u32 = 1 << 11;
pub const HOME: u32 = 1 << 12;
pub const DPAD_UP: u32 = 1 << 13;
pub const DPAD_DOWN: u32 = 1 << 14;
pub const DPAD_LEFT: u32 = 1 << 15;
pub const DPAD_RIGHT: u32 = 1 << 16;
pub const TOUCHPAD: u32 = 1 << 17;

/// A gamepad's buttons by position. Apple maps a pad's bottom face button to `A`, right to `B`,
/// left to `X`, top to `Y`; on a DualShock those are Cross, Circle, Square, Triangle. `buttonMenu`
/// is the left centre button (Create/Share) and `buttonOptions` the right one (Options/Start).
pub fn buttons(bits: u32) -> u32 {
    let mut out = 0u32;
    let mut set = |condition: bool, button: Button| {
        if condition {
            out |= 1 << bit(button);
        }
    };
    set(bits & A != 0, Button::Cross);
    set(bits & B != 0, Button::Circle);
    set(bits & X != 0, Button::Square);
    set(bits & Y != 0, Button::Triangle);
    set(bits & L1 != 0, Button::L1);
    set(bits & R1 != 0, Button::R1);
    set(bits & L2 != 0, Button::L2);
    set(bits & R2 != 0, Button::R2);
    set(bits & L3 != 0, Button::L3);
    set(bits & R3 != 0, Button::R3);
    set(bits & OPTIONS != 0, Button::Options);
    set(bits & MENU != 0, Button::Create);
    set(bits & HOME != 0, Button::Ps);
    set(bits & TOUCHPAD != 0, Button::Touchpad);
    set(bits & DPAD_UP != 0, Button::Up);
    set(bits & DPAD_DOWN != 0, Button::Down);
    set(bits & DPAD_LEFT != 0, Button::Left);
    set(bits & DPAD_RIGHT != 0, Button::Right);
    out
}

/// Sticks and triggers in the pad grammar: GameController gives -1..1 floats (up and right
/// positive) already dead-zoned by the driver, and 0..1 triggers; the model's stick bytes are
/// 0 left/up, 128 at rest, 255 right/down, with no extra dead zone.
pub fn axes(left: (f32, f32), right: (f32, f32), l2: f32, r2: f32) -> Axes {
    let across = |value: f32| across_byte(value);
    let down = |value: f32| across_byte(-value);
    let trigger = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Axes {
        left: (across(left.0), down(left.1)),
        right: (across(right.0), down(right.1)),
        l2: trigger(l2),
        r2: trigger(r2),
    }
}

/// One -1..1 float to the model's 0..255 byte, -1 at 0 and +1 at 255.
fn across_byte(value: f32) -> u8 {
    ((value.clamp(-1.0, 1.0) + 1.0) * 0.5 * 255.0).round() as u8
}

/// Whether a controller's vendor name is Sony's, so the IOHID raw-report source owns the pad
/// (the M4 "which source wins" rule: IOHID wins for Sony, GameController for the rest).
pub fn is_sony(vendor_name: &str) -> bool {
    let name = vendor_name.to_ascii_lowercase();
    ["sony", "dualshock", "dualsense", "playstation"]
        .into_iter()
        .any(|marker| name.contains(marker))
}
