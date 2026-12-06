#![allow(clippy::expect_used)]

//! Synthetic draws for this module's tests: command words, programs in memory, and the
//! request they make. There is no device.

use os::{GuestAccess, RegistryError};

#[path = "../../../../../tests/support/gfx10_words.rs"]
pub mod words;

use super::super::Draw;
use super::super::modules::Modules;
use super::{Made, request};
use crate::formats::gfx10::decode;
use crate::model::gfx10::DrawSource;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10::State;
use crate::services::renderer::bound::Lookup;
use crate::services::renderer::request::TextureKey;
use words::*;

const VERTEX: u64 = 0x1000;
pub const SOLID_AT: u64 = 0x2000;
pub const KILLING_AT: u64 = 0x3000;
/// Exports depth (`exp mrtz v0, off, off, off done vm`).
pub const EXPORTING_AT: u64 = 0x3800;
const EXPORTING: [u32; 4] = [0x7e00_0280, 0xf800_1881, 0, 0xbf81_0000];
/// Where `build_placed` puts its program. The memory ends 0x600 bytes later.
pub const PLACED_AT: u64 = 0x3a00;
pub const TARGET: u64 = 0x1_8101_0000;
pub const SIZE: (u32, u32) = (128, 64);

/// Memory from 0.
struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        let found = self.0.get(start..start + bytes.len());
        let unmapped = || RegistryError::new("test", "memory", format!("{address:#x}"));
        bytes.copy_from_slice(found.ok_or_else(unmapped)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("a draw writes nothing")
    }
}

fn memory() -> Memory {
    let mut bytes = vec![0; 0x4000];
    let programs = [
        (VERTEX, program(&RECTANGLE, 1)),
        (SOLID_AT, program(&SOLID, 2)),
        (KILLING_AT, program(&KILLING, 3)),
        (EXPORTING_AT, program(&EXPORTING, 4)),
    ];
    for (address, program) in programs {
        bytes[address as usize..address as usize + program.len()].copy_from_slice(&program);
    }
    Memory(bytes)
}

/// The request of a draw of three vertices after these words. Nothing was drawn before it.
pub fn build(packets: &[Vec<u32>]) -> Result<Option<Made>, String> {
    build_on(packets, true)
}

/// As `build`, on a device that can (`preserves`) or can't keep special floats.
pub fn build_on(packets: &[Vec<u32>], preserves: bool) -> Result<Option<Made>, String> {
    build_over(packets, &Rendered::default(), (preserves, true))
}

/// As `build`, after draws into these targets. The device can or can't keep special floats,
/// and can or can't take any depth range.
pub fn build_over(
    packets: &[Vec<u32>],
    rendered: &Rendered,
    device: (bool, bool),
) -> Result<Option<Made>, String> {
    run(packets, rendered, device, &memory())
}

/// As `build`, with another program in memory, at `PLACED_AT`.
pub fn build_placed(packets: &[Vec<u32>], program: &[u8]) -> Result<Option<Made>, String> {
    build_placed_over(packets, program, &Rendered::default())
}

/// As `build_placed`, after draws into these targets.
pub fn build_placed_over(
    packets: &[Vec<u32>],
    program: &[u8],
    rendered: &Rendered,
) -> Result<Option<Made>, String> {
    let mut memory = memory();
    let start = PLACED_AT as usize;
    memory.0[start..start + program.len()].copy_from_slice(program);
    run(packets, rendered, (true, true), &memory)
}

/// As `build`, with `bytes` in memory at `address` (past the programs).
pub fn build_with(
    packets: &[Vec<u32>],
    address: u64,
    bytes: &[u8],
) -> Result<Option<Made>, String> {
    let mut memory = memory();
    let start = address as usize;
    memory.0.resize(memory.0.len().max(start + bytes.len()), 0);
    memory.0[start..start + bytes.len()].copy_from_slice(bytes);
    run(packets, &Rendered::default(), (true, true), &memory)
}

fn run(
    packets: &[Vec<u32>],
    rendered: &Rendered,
    (preserves, unrestricted_depth): (bool, bool),
    memory: &Memory,
) -> Result<Option<Made>, String> {
    let mut state = State::new().expect("a state");
    let all = packets.concat();
    let mut offset = 0;
    while offset < all.len() {
        let (command, length) = decode(&all, offset).expect("a packet");
        assert_eq!(state.apply(&command, memory), Ok(true));
        offset += length;
    }
    let draw = Draw {
        state: &state,
        source: DrawSource::Generated,
        count: 3,
        point: 1,
        unrestricted_depth,
        alpha_targets: true,
    };
    // Each build compiles for itself and reads each texture as new: nothing is kept from one
    // to the next.
    let modules = Modules::default();
    let textures = |_: &TextureKey| None;
    let (tables, table_images) = (Default::default(), Default::default());
    let kept = (
        rendered,
        &modules,
        &textures as Lookup,
        (&tables, &table_images),
    );
    request(draw, kept, preserves, memory).map_err(|error| error.to_string())
}

/// Checks that the draw is refused, with all of these in the reason.
pub fn refused(packets: &[Vec<u32>], parts: &[&str]) {
    let error = build(packets).err();
    let error = error.unwrap_or_else(|| "it was not refused".to_owned());
    for part in parts {
        assert!(error.contains(part), "{part}: {error}");
    }
}

/// Binds the vertex program for one rectangle over the whole target, at this depth.
pub fn rectangle(z: f32) -> Vec<u32> {
    vertex(VERTEX, 1, &[(-1f32).to_bits(), z.to_bits()])
}

/// A colour draw of one rectangle. Later words win.
pub fn colored() -> Vec<Vec<u32>> {
    vec![
        rectangles(SIZE.0, SIZE.1),
        rectangle(0.0),
        pixel(SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, SIZE, 27, 1),
    ]
}

/// The packets with more after them.
pub fn and(mut packets: Vec<Vec<u32>>, more: Vec<u32>) -> Vec<Vec<u32>> {
    packets.push(more);
    packets
}
