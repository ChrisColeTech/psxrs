//! Draws made from a seed: small ones over several colour and depth targets, with several
//! programs, textures, vertex and index buffers, blends, scissors and depth tests. Targets are
//! sampled after they are drawn, whole and in part, and packets change what the next draws
//! read. It needs the test's `scene` (`texture_scene`).

#![allow(dead_code, clippy::expect_used)]

#[path = "batch_scene/draws.rs"]
pub mod draws;
#[path = "batch_scene/programs.rs"]
mod programs;

use draws::{between, bind, draw, resources, state, vertices, with_depth};
use gpu::Host;
use os::{CommandBuffer, GraphicsHost, Surface};
pub use programs::memory;
use programs::texels;

use super::scene::{BASE, Memory, VERTEX, operation, own_level, place, program, set};

pub const SIDE: u32 = 128;
/// Colour targets: the draws use the first four, and the last two show the depth targets.
pub const COLORS: u32 = 6;
const DRAWN: u32 = 4;
const DEPTHS: u32 = 2;
/// How many programs of each kind there are. They differ in a constant that nothing uses.
const VARIANTS: u32 = 8;
const TEXTURES: u32 = 16;
/// A T#'s data format and number format for one 32-bit float.
const DEPTH_TEXELS: u32 = 4 | 7 << 6;

pub const FLAT: u64 = BASE;
pub const SAMPLED: u64 = BASE + 0x2000;
const COLORED: u64 = BASE + 0x4000;
pub const VERTICES: u64 = BASE + 0x5000;
const FETCHING: u64 = BASE + 0x7000;
const FETCH: u64 = BASE + 0x8000;
const TABLE: u64 = BASE + 0x8400;
const STREAM: u64 = BASE + 0x8800;
const INDICES: u64 = BASE + 0x8c00;
pub const LABEL: u64 = BASE + 0x9000;
const PICTURES: u64 = BASE + 0x1_0000;
const COMMANDS: u64 = BASE + 0x4_0000;

pub struct Random(pub u64);

impl Random {
    /// A number below `limit` (splitmix64).
    pub fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % u64::from(limit)) as u32
    }

    fn one_in(&mut self, limit: u32) -> bool {
        self.below(limit) == 0
    }

    /// Sixteenths, from 0 to 1.
    fn part(&mut self) -> u32 {
        (self.below(17) as f32 / 16.0).to_bits()
    }
}

pub fn color(index: u32) -> u64 {
    0x200_0000 + u64::from(index) * 0x10_0000
}

pub fn depth(index: u32) -> u64 {
    0x300_0000 + u64::from(index) * 0x10_0000
}

pub fn picture(index: u32) -> u64 {
    PICTURES + u64::from(index) * 0x400
}

/// Draws that give every target known content.
pub fn start() -> Vec<Vec<u32>> {
    let clear = |index: u32| {
        let grey = 0.5f32.to_bits();
        let mut words = state(color(index));
        words.extend(with_depth(index % DEPTHS, Some(grey)));
        words.extend(bind(0x2c48, VERTICES, &[0]));
        words.extend(bind(0x2c08, FLAT, &[grey; 4]));
        [words, vertices(false)].concat()
    };
    (0..COLORS).map(clear).collect()
}

/// Draws that show each depth target in a colour target.
pub fn finish() -> Vec<Vec<u32>> {
    let show = |index: u32| {
        let user = resources(depth(index), SIDE, SIDE, DEPTH_TEXELS);
        let mut words = state(color(DRAWN + index));
        words.extend(bind(0x2c48, VERTICES, &[0]));
        words.extend(bind(0x2c08, SAMPLED, &user));
        [words, vertices(false)].concat()
    };
    (0..DEPTHS).map(show).collect()
}

/// The steps of one scene, each with at most one draw. `events` adds packets between them.
pub fn steps(random: &mut Random, draws: u32, events: bool) -> Vec<Vec<u32>> {
    let mut steps = start();
    for label in 1..=draws {
        let into = random.below(DRAWN);
        steps.push(draw(random, into));
        if events && random.one_in(2) {
            steps.push(between(random, label));
        }
    }
    steps.extend(finish());
    steps
}

/// Submits these steps as one command buffer.
pub fn submit(host: &Host, memory: &Memory, steps: &[Vec<u32>]) -> Result<(), String> {
    let commands = place(memory, COMMANDS, &steps.concat());
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let ran = host.submit(&[(commands, none)], memory);
    ran.map(drop).map_err(|error| error.to_string())
}

/// Every pixel of a colour target, as B, G, R, A bytes.
pub fn pixels_of(host: &Host, memory: &Memory, index: u32) -> Vec<u8> {
    let surface = Surface {
        address: color(index),
        width: SIDE,
        height: SIDE,
        pitch: SIDE,
        pixel_format: 0x8000_0000,
        tiled: true,
    };
    host.present(Some(&surface), memory).expect("present");
    host.last_frame().expect("a frame").2
}

/// Every pixel of every colour target, in order.
pub fn pixels(host: &Host, memory: &Memory) -> Vec<u8> {
    let each = (0..COLORS).map(|index| pixels_of(host, memory, index));
    each.collect::<Vec<_>>().concat()
}
