//! The PS5 draws' depth range extension changes nothing for the PS4. Its viewport is held to
//! 0 to 1 with the extension on, on physical device 1. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[allow(unused_imports)]
mod services;

use constants::PHYSICAL_DEVICE_INDEX;
use gpu::model::pipeline_state::viewport;
use gpu::{Registers, model};
use services::platform::Context;

/// The depths of a PS4 viewport with this z scale, z offset and clip control.
fn depths(scale: f32, offset: f32, clip: u32) -> [f32; 2] {
    let mut registers = Registers::new().expect("registers");
    let place = [960.0, 960.0, -540.0, 540.0, scale, offset].map(f32::to_bits);
    let writes: [(u32, &[u32]); 3] = [(0xa10f, &place), (0xa206, &[0x3f]), (0xa204, &[clip])];
    for (first, values) in writes {
        registers.write(first, values).expect("a write");
    }
    let found = viewport(&registers).expect("a viewport");
    [found.min_depth, found.max_depth]
}

#[test]
fn a_ps4_viewport_is_held_to_0_to_1_with_the_extension_on() {
    if std::env::var("PSXRS_VULKAN").as_deref() == Ok("1") {
        let context = Context::create(PHYSICAL_DEVICE_INDEX).expect("physical device 1");
        // The device is created with the extension exactly when this is set.
        assert!(context.supported.unrestricted_depth_range);
    } else {
        println!("only the values: set PSXRS_VULKAN=1 for a device with the extension on");
    }
    let from_zero = 1 << 19;
    for (scale, offset, clip, wanted) in [
        (1.0, 0.0, 0, [0.0, 1.0]),
        (0.5, 0.5, 0, [0.0, 1.0]),
        (2.0, -1.0, from_zero, [0.0, 1.0]),
        (-3.0, 2.0, from_zero, [1.0, 0.0]),
        (0.5, 0.25, from_zero, [0.25, 0.75]),
        (0.0, -0.5, from_zero, [0.0, 0.0]),
        (0.0, 1.5, 0, [1.0, 1.0]),
    ] {
        assert_eq!(depths(scale, offset, clip), wanted, "{scale} {offset}");
    }
}
