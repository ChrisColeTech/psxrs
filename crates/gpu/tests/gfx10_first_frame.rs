//! The two programs inside Tetris Forever's executable that its first frame clears with, on
//! physical device 1. Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<extracted title
//! folder>`. The programs are read when the test runs.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
mod services;

use ash::vk::{Format, PrimitiveTopology};
use gfx10_device::{Device, Draw, enabled, user_words};
use gfx10_support::title;
use gpu::model;
use shader::{CompiledShader, compile};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 10;

/// The vertex program exports its instance as the layer, and the target has one layer. The
/// vertices 0 to 3 are (-1, -1), (1, -1), (-1, 1) and (1, 1). The title draws the first three
/// as a rectangle list, which covers what all four cover as a strip. Three of them as a
/// triangle cover half of that. The pixel program's user data is the colour.
#[test]
fn the_clear_covers_the_target_as_a_rectangle_and_half_of_it_as_a_triangle() {
    let (Some(folder), true) = (title::folder(), enabled()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    let programs = title::programs(&folder);
    let translated = |name: &str, user_data: &[u32]| -> CompiledShader {
        let found = programs.iter().find(|named| named.name == name);
        let program = &found.unwrap_or_else(|| panic!("no {name}")).program;
        let mut binary = program.binary(user_data.to_vec()).expect("a binary");
        binary.registers.target_layers = Some(1);
        compile(&binary).unwrap_or_else(|error| panic!("{name}: {error}"))
    };
    let color = [0.2_f32, 0.4, 0.6, 0.8].map(f32::to_bits);
    let vertex = translated("eboot.bin@13f1f88", &[]);
    let pixel = translated("eboot.bin@13f2e58", &color);
    let mut device = Device::create();
    println!("{}", device.name);
    for (topology, count, all) in [
        (PrimitiveTopology::TRIANGLE_STRIP, 4, true),
        (PrimitiveTopology::TRIANGLE_LIST, 3, false),
    ] {
        let texels = device.draw(Draw {
            vertex: &vertex,
            vertex_bindings: user_words(&vertex, &[]),
            pixel: &pixel,
            pixel_bindings: user_words(&pixel, &color),
            format: Format::R8G8B8A8_UNORM,
            size: (WIDTH, HEIGHT),
            topology,
            vertices: (0, count),
            indices: &[],
        });
        let filled = texels.iter().filter(|texel| **texel != 0).count();
        println!("{topology:?} of {count}: {filled} of 160 pixels drawn");
        for (index, found) in (0..).zip(texels) {
            let (x, y) = (2 * (index % WIDTH) + 1, 2 * (index / WIDTH) + 1);
            // Whether x + y is below 0 in clip space.
            let covered = all || x * HEIGHT + y * WIDTH < 2 * WIDTH * HEIGHT;
            let wanted = if covered { [51, 102, 153, 204] } else { [0; 4] };
            assert_eq!(found.to_le_bytes(), wanted, "{topology:?}, pixel {index}");
        }
    }
}
