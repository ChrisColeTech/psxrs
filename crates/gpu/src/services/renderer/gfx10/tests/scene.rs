#![allow(clippy::expect_used)]

//! Synthetic draws for this module's tests: command words, programs in memory, and the
//! request they make. There is no device.

use os::{GuestAccess, RegistryError};

#[path = "../../../../../tests/support/gfx10_words.rs"]
pub mod words;

use super::super::Draw;
use super::{Made, request};
use crate::formats::gfx10::decode;
use crate::model::gfx10::DrawSource;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10::State;
use words::*;

const VERTEX: u64 = 0x1000;
pub const SOLID_AT: u64 = 0x2000;
pub const KILLING_AT: u64 = 0x3000;
/// Exports depth (`exp mrtz v0, off, off, off done vm`).
pub const EXPORTING_AT: u64 = 0x3800;
const EXPORTING: [u32; 4] = [0x7e00_0280, 0xf800_1881, 0, 0xbf81_0000];
/// Saves its lanes, turns on helper lanes, and puts the saved lanes back before its export.
pub const HELPING_AT: u64 = 0x3a00;
const HELPING: [u32; 7] = [
    0xbeea_047e, // s_mov_b64 vcc, exec
    0xbefe_0a7e, // s_wqm_b64 exec, exec
    0x7e00_0200, // v_mov_b32 v0, s0
    0xbefe_046a, // s_mov_b64 exec, vcc
    0xf800_1c0f, // exp mrt0 v0, v0, v0, v0 done compr vm
    0,
    0xbf81_0000,
];
/// As `HELPING`, but the lanes it puts back are the result of a comparison.
pub const LOSING_AT: u64 = 0x3c00;
const LOSING: [u32; 7] = [
    0xbefe_0a7e,
    0x7e00_0200,
    0x7d84_0080, // v_cmp_eq_u32 vcc, 0, v0
    0xbefe_046a,
    0xf800_1c0f,
    0,
    0xbf81_0000,
];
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
        (HELPING_AT, program(&HELPING, 5)),
        (LOSING_AT, program(&LOSING, 6)),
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
    (preserves, unrestricted_depth): (bool, bool),
) -> Result<Option<Made>, String> {
    let (memory, mut state) = (memory(), State::new().expect("a state"));
    let all = packets.concat();
    let mut offset = 0;
    while offset < all.len() {
        let (command, length) = decode(&all, offset).expect("a packet");
        assert_eq!(state.apply(&command, &memory), Ok(true));
        offset += length;
    }
    let draw = Draw {
        state: &state,
        source: DrawSource::Generated,
        count: 3,
        point: 1,
        unrestricted_depth,
    };
    request(draw, rendered, preserves, &memory).map_err(|error| error.to_string())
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
