#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): two draws of one submit read a texture at the same address, and
//! the constant engine puts a different one there for each, in order by the counters. It goes
//! through `gpu::Host` (executor, renderer, flip) on physical device 1, and every pixel is
//! checked: each half of the screen has its own draw's colour, so neither the order nor the
//! textures kept between draws gave a draw the other's.

#[path = "support/texture_scene.rs"]
mod scene;

use scene::{BASE, Memory, SCREEN, SIZE, TEXTURES, VERTEX, operation, own_level, place, screen};

/// An 8 x 8 linear RGBA texture with 16 texels in each stored row.
const TEXELS: u32 = 16 * 8;

/// The constant engine fills the texture with one colour and counts it.
fn publish(color: [u8; 4]) -> Vec<u32> {
    let mut data = vec![0];
    data.resize(1 + TEXELS as usize, u32::from_le_bytes(color));
    let dump = operation(0x83, &[0, TEXELS, TEXTURES as u32, 0]);
    [operation(0x81, &data), dump, operation(0x84, &[0])].concat()
}

/// A draw over the columns from `left` to `right`, after its constants.
fn draw(left: u32, right: u32) -> Vec<u32> {
    [
        operation(0x69, &[0x90, 1 << 31 | left, SIZE << 16 | right]),
        operation(0x86, &[0]),
        operation(0x2d, &[3, 2]),
        operation(0x85, &[0]),
    ]
    .concat()
}

#[test]
fn two_draws_of_one_address_show_their_own_constants() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = gpu::Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory::new(0x10_0000);
    let texture = [
        (TEXTURES >> 8) as u32,
        10 << 20,
        7 | 7 << 14,
        0xfac | 8 << 20 | 9 << 28,
        15 << 13,
        0,
        0,
        0,
    ];
    // Clamped, point filters.
    let resources = [&texture[..], &[0x92, 0, 0, 0]].concat();
    let state = scene::state(&memory, SCREEN, (&VERTEX, &[]), (&own_level(), &resources));
    let half = SIZE / 2;
    let draws = [state, draw(0, half), draw(half, SIZE)].concat();
    // Twice: the second submit's first draw finds the other colour where the first left it.
    for [first, second] in [
        [[255, 0, 0, 255], [0, 0, 255, 255]],
        [[0, 255, 0, 255], [255, 255, 0, 255]],
    ] {
        let wait = operation(0x88, &[1]);
        let constants = [publish(first), wait, publish(second)].concat();
        let buffers = [(
            place(&memory, BASE + 0x2000, &draws),
            place(&memory, BASE + 0x3000, &constants),
        )];
        os::GraphicsHost::submit(&host, &buffers, &memory).expect("submit");
        let found = screen(&host, &memory);
        assert_eq!(found.len(), (SIZE * SIZE) as usize, "a whole frame");
        for (index, pixel) in (0..).zip(&found) {
            let color = if index % SIZE < half { first } else { second };
            let (x, y) = (index % SIZE, index / SIZE);
            assert_eq!(pixel[..], color[..3], "the pixel at ({x}, {y})");
        }
    }
}
