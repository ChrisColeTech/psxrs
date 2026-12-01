#![allow(clippy::expect_used)]

//! Draw requests from synthetic command words, with no device. The device tests
//! (`gfx10_frame`) draw them.

use std::sync::Mutex;

use ash::vk;
use os::{GuestAccess, RegistryError};

#[path = "../../../../../tests/support/gfx10_words.rs"]
mod words;

use super::super::Draw;
use super::{Made, request};
use crate::formats::gfx10::decode;
use crate::model::gfx10::DrawSource;
use crate::model::gfx10::surfaces::Rendered;
use crate::services::gfx10::State;
use words::*;

const VERTEX: u64 = 0x1000;
const SOLID_AT: u64 = 0x2000;
const KILLING_AT: u64 = 0x3000;
const TARGET: u64 = 0x1_8101_0000;
const DEPTH: u64 = 0x1_8201_0000;
const STENCIL: u64 = 0x1_8301_0000;
const SIZE: (u32, u32) = (128, 64);

/// Memory from 0, and the first address each read starts at.
struct Memory(Vec<u8>, Mutex<Vec<u64>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.1.lock().expect("reads").push(address);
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
    ];
    for (address, program) in programs {
        bytes[address as usize..address as usize + program.len()].copy_from_slice(&program);
    }
    Memory(bytes, Mutex::default())
}

/// The request of a draw of three vertices after these words.
fn build(packets: &[Vec<u32>], rendered: &Rendered) -> Result<Option<Made>, String> {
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
    };
    request(draw, rendered, &memory).map_err(|error| error.to_string())
}

fn refused(packets: &[Vec<u32>], parts: &[&str]) {
    let error = build(packets, &Rendered::default()).err();
    let error = error.unwrap_or_else(|| "it was not refused".to_owned());
    for part in parts {
        assert!(error.contains(part), "{part}: {error}");
    }
}

/// A colour draw of one rectangle. Later words win.
fn colored() -> Vec<Vec<u32>> {
    let z = [(-1f32).to_bits(), 0];
    vec![
        rectangles(SIZE.0, SIZE.1),
        vertex(VERTEX, 1, &z),
        pixel(SOLID_AT, 2, 4, &[0; 4]),
        color(TARGET, SIZE, 27, 1),
    ]
}

fn and(mut packets: Vec<Vec<u32>>, more: Vec<u32>) -> Vec<Vec<u32>> {
    packets.push(more);
    packets
}

#[test]
fn a_colour_draw_has_its_full_address_its_channel_order_and_its_rectangles() {
    let made = build(&colored(), &Rendered::default());
    let made = made.expect("a request").expect("pixels");
    let target = made.request.color.expect("a colour target");
    assert_eq!(
        (target.address, target.width, target.height),
        (TARGET, 128, 64)
    );
    assert_eq!(target.format, vk::Format::B8G8R8A8_UNORM);
    assert!(
        made.request.geometry.is_some(),
        "a geometry stage makes them"
    );
    assert!(made.request.pixel.is_some() && made.request.depth.is_none());
    let view = made.request.viewport;
    assert_eq!((view.y, view.height), (64.0, -64.0), "y points up");
    let area = made.request.scissor;
    assert_eq!((area.left, area.right, area.bottom), (0, 128, 64));
    assert_eq!(made.targets.len(), 1);
    // Order 0 is red first.
    let packets = and(colored(), color(TARGET, SIZE, 0, 0));
    let made = build(&packets, &Rendered::default()).expect("a request");
    let format = made
        .expect("pixels")
        .request
        .color
        .map(|target| target.format);
    assert_eq!(format, Some(vk::Format::R8G8B8A8_UNORM));
}

/// The title's depth control: every test and the depth write are off.
#[test]
fn depth_control_0x7007b0_uses_no_depth_surface() {
    let surface = depth(DEPTH, STENCIL, SIZE, 0);
    let packets = and(and(colored(), surface), context(0x200, &[0x0070_07b0]));
    let made = build(&packets, &Rendered::default()).expect("a request");
    let made = made.expect("pixels").request;
    assert!(made.depth.is_none() && !made.depth_test.test && !made.depth_test.write);
    // Each bit that turns something on is refused or uses the surface.
    for (bit, named) in [(1, "stencil test"), (8, "bounds"), (1 << 30, "conditional")] {
        let set = context(0x200, &[0x0070_07b0 | bit]);
        let packets = and(and(colored(), depth(DEPTH, STENCIL, SIZE, 0)), set);
        refused(&packets, &[named, "0x200"]);
    }
}

/// A clear writes its value whatever the draw's own tests and depth are. The inherited pixel
/// program, which only exports colour, is left out: with its register unset, it can't be run.
#[test]
fn a_depth_clear_replaces_both_planes_and_runs_no_pixel_program() {
    let clear = [
        rectangles(SIZE.0, SIZE.1),
        vertex(VERTEX, 1, &[0, 0]),
        shader(8, &[(SOLID_AT >> 8) as u32, 0]),
        shader(6, &[2]),
        no_color(),
        depth(DEPTH, STENCIL, SIZE, 0x4000_0000),
        clears(0.75, 0x21),
        context(0x200, &[0x777]),
    ];
    let made = build(&clear, &Rendered::default());
    let made = made.expect("HTILE makes no difference").expect("pixels");
    let request = made.request;
    assert!(request.pixel.is_none() && request.color.is_none());
    assert_eq!(request.depth.expect("depth").target.address, DEPTH);
    let test = request.depth_test;
    assert_eq!((test.test, test.write, test.compare), (true, true, 7));
    assert_eq!(
        (request.viewport.min_depth, request.viewport.max_depth),
        (0.75, 0.75)
    );
    let (front, back) = request.stencil.expect("stencil");
    assert_eq!(
        (front.reference, front.write_mask, back.reference),
        (0x21, 0xff, 0x21)
    );
    assert_eq!(made.targets[0].layout.htile, 0x4000_0000);
    // The same program, if it could leave pixels out.
    let killing = [shader(8, &[(KILLING_AT >> 8) as u32, 0]), shader(6, &[3])].concat();
    let packets = and(clear.to_vec(), killing);
    refused(&packets, &["could do something", "v_cmpx_gt_u32"]);
    // And one that the register says runs anyway.
    refused(
        &and(clear.to_vec(), context(0x203, &[0x400])),
        &["0x203", "0x400"],
    );
    // With HTILE, a test could read it.
    let tested = and(
        clear.to_vec(),
        [context(0, &[0]), context(0x200, &[0x76])].concat(),
    );
    refused(&tested, &["HTILE", "0x40000000"]);
}

#[test]
fn what_is_not_built_is_refused_with_its_register_and_value() {
    for (more, parts) in [
        (context(0x1b7, &[5]), ["0x1b7", "0x5"]),
        (config(0x24b, 1), ["user-config register 0x24b", "0x1"]),
        (shader(0x48, &[7]), ["shader register 0x48", "0x7"]),
        (config(0x242, 6), ["primitive type 6", "0x242"]),
        (context(0x29b, &[2]), ["0x29b", "0x2, not 0x3"]),
        (
            context(0x205, &[2]),
            ["rectangle list that culls", "0x205 is 0x2"],
        ),
        (context(0x31c, &[0x1000_8028]), ["0x31c", "0x10008028"]),
        (context(0x31c, &[0x8628]), ["number type 6", "0x8628"]),
        (context(0x3b8, &[0x4dc4_0000]), ["0x3b8", "0x4dc40000"]),
        (context(0x31b, &[1 << 13]), ["0x31b", "0x2000"]),
        (context(0x8e, &[7, 0xf]), ["0x7", "0x8e"]),
        (context(0x206, &[0x3f]), ["0x206", "0x3f"]),
        (context(0x83, &[0xfffe]), ["clip rectangles", "0xfffe"]),
        (context(0x203, &[0x50]), ["0x203", "0x50"]),
        (context(0x2d5, &[0x0240_2000]), ["wave", ""]),
        (context(0x80, &[4]), ["window offset", "0x4"]),
        (shader(0x80, &[9]), ["no footer", "00000009"]),
    ] {
        refused(&and(colored(), more), &parts);
    }
}

/// The pixel program's wave size is in a register whose value after a clear isn't settled. A
/// draw that runs the program needs it. Nothing here reads the other unsettled registers.
#[test]
fn only_a_draw_that_reads_an_unsettled_register_is_refused() {
    let mut bound = colored();
    bound[2] = shader(8, &[(SOLID_AT >> 8) as u32, 0]);
    let rest = [
        shader(6, &[2]),
        shader(0xa, &[0x022c_0000, 8]),
        context(0x1b3, &[2, 2]),
        context(0x1b8, &[0x0100_0000]),
        context(0x1c4, &[0, 4]),
        context(0x203, &[0x10]),
    ];
    let packets = and(bound, rest.concat());
    refused(&packets, &["context register 0x1b6", "not settled"]);
    let settled = and(packets, context(0x1b6, &[0]));
    assert!(build(&settled, &Rendered::default()).is_ok());
}
