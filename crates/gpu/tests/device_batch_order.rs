#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): each thing that a batch must keep in order, on physical device
//! 1, through `gpu::Host`. Every case is one submit, and every pixel is checked.

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use batch::draws::{bind, resources, state, vertices, with_depth, write};
use batch::{FLAT, LABEL, Random, SAMPLED, SIDE, VERTICES, color, depth, memory, picture, submit};
use gpu::{Host, HostOptions};
use os::{GuestAccess, RegistryError};
use scene::{Memory, operation, set};

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn host() -> Option<(Host, Memory)> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(HostOptions::default()).expect("host");
    Some((host, memory(&mut Random(1))))
}

/// One colour over these columns of a colour target, at this depth.
fn flat(into: u32, [left, right]: [u32; 2], colour: [u8; 4], z: f32) -> Vec<u32> {
    let user = colour.map(|value| (f32::from(value) / 255.0).to_bits());
    [
        set(0xa081, &[1 << 31 | left, SIDE << 16 | right]),
        bind(0x2c48, VERTICES, &[z.to_bits()]),
        bind(0x2c08, FLAT, &user),
        set(0xa318, &[(color(into) >> 8) as u32]),
        vertices(false),
    ]
    .concat()
}

/// What is at `address`, `side` texels wide, over a whole colour target.
fn sampled(into: u32, address: u64, (side, pitch): (u32, u32), format: u32) -> Vec<u32> {
    let user = resources(address, side, pitch, format);
    let mut words = state(color(into));
    words.extend(bind(0x2c48, VERTICES, &[0]));
    words.extend(bind(0x2c08, SAMPLED, &user));
    [words, vertices(false)].concat()
}

/// A target's pixels as red, green, blue and alpha.
fn target(host: &Host, memory: &Memory, index: u32) -> Vec<[u8; 4]> {
    let all = batch::pixels_of(host, memory, index);
    let texels = all.as_chunks::<4>().0.iter();
    texels.map(|&[b, g, r, a]| [r, g, b, a]).collect()
}

/// The target has these colours in columns from the left, each up to its end.
fn columns(found: &[[u8; 4]], wanted: &[([u8; 4], u32)], what: &str) {
    assert_eq!(found.len() as u32, SIDE * SIDE, "{what}");
    for (index, texel) in (0..).zip(found) {
        let column = index % SIDE;
        let part = wanted.iter().find(|(_, end)| column < *end);
        let (x, y) = (column, index / SIDE);
        let wanted = part.map(|(colour, _)| colour);
        assert_eq!(Some(texel), wanted, "{what}: ({x}, {y})");
    }
}

/// Each draw has its own data at the one place in guest memory, or in the draw's own words,
/// even past the largest batch; blending over one target is in order.
#[test]
fn many_draws_keep_their_own_data_and_their_order() {
    let Some((host, memory)) = host() else { return };
    let mut steps = vec![state(color(0)), flat(0, [0, SIDE], BLUE, 0.0)];
    let colour = |index: u32| [index as u8, (index * 3) as u8, 255 - index as u8, 255];
    for index in 0..SIDE {
        steps.push(flat(0, [index, index + 1], colour(index), 0.0));
    }
    // Each of these covers the columns before it, so only its last column shows.
    for index in (0..SIDE).rev() {
        steps.push(flat(1, [0, index + 1], colour(index), 0.0));
    }
    // Added 51 times: 255, or less when any draw didn't see the one before it.
    let add = 1 << 30 | 1 | 1 << 8;
    steps.push(flat(2, [0, SIDE], [0, 0, 0, 0], 0.0));
    steps.push(set(0xa1e0, &[add]));
    steps.extend((0..51).map(|_| flat(2, [0, SIDE], [5, 5, 5, 5], 0.0)));
    submit(&host, &memory, &steps).expect("submit");
    let each: Vec<_> = (0..SIDE).map(|at| (colour(at), at + 1)).collect();
    columns(&target(&host, &memory, 0), &each, "own data");
    columns(&target(&host, &memory, 1), &each, "order");
    columns(&target(&host, &memory, 2), &[([255; 4], SIDE)], "blending");
}

/// A texture that is changed between two draws: each draws the one it found, whether a data
/// write or a DMA copy changed it, with no fence between them.
#[test]
fn a_texture_changed_between_draws() {
    let Some((host, memory)) = host() else { return };
    let texels = |colour: [u8; 4]| [u32::from_le_bytes(colour); 128];
    let at = picture(0);
    let copy = [0, picture(1) as u32, 0, at as u32, 0, 512];
    let steps = [
        write(at, &texels(RED)),
        write(picture(1), &texels(BLUE)),
        sampled(0, at, (8, 16), 10),
        write(at, &texels(GREEN)),
        sampled(1, at, (8, 16), 10),
        operation(0x50, &copy),
        sampled(2, at, (8, 16), 10),
        write(at, &texels(RED)),
        sampled(3, at, (8, 16), 10),
    ];
    submit(&host, &memory, &steps).expect("submit");
    for (index, colour) in (0..).zip([RED, GREEN, BLUE, RED]) {
        let what = format!("draw {index}");
        columns(&target(&host, &memory, index), &[(colour, SIDE)], &what);
    }
}

/// A target drawn, sampled whole and in part, drawn again and sampled again: each sample sees
/// the draws before it and none after it. So does a depth target's.
#[test]
fn a_target_drawn_then_sampled() {
    let Some((host, memory)) = host() else { return };
    let half = SIDE / 2;
    let (whole, part) = ((SIDE, SIDE), (half, SIDE));
    let source = color(0);
    let depths = |value: f32| {
        let mut words = state(color(5));
        words.extend(with_depth(0, Some(value.to_bits())));
        [words, flat(5, [0, SIDE], RED, 0.0)].concat()
    };
    let shown = |into| sampled(into, depth(0), whole, 4 | 7 << 6);
    let steps = [
        state(source),
        flat(0, [0, SIDE], RED, 0.0),
        flat(0, [0, half], GREEN, 0.0),
        sampled(1, source, whole, 10),
        sampled(2, source, part, 10),
        state(source),
        flat(0, [0, SIDE], BLUE, 0.0),
        sampled(3, source, part, 10),
        depths(1.0),
        shown(4),
        depths(0.0),
        shown(2),
    ];
    submit(&host, &memory, &steps[..8]).expect("submit");
    // The target is stored as BGRA, and the T# reads its channels in memory order, so a
    // sampled red is blue and a sampled blue is red.
    let found = target(&host, &memory, 1);
    columns(&found, &[(GREEN, half), (BLUE, SIDE)], "whole, before");
    columns(&target(&host, &memory, 2), &[(GREEN, SIDE)], "part, before");
    columns(&target(&host, &memory, 3), &[(RED, SIDE)], "part, after");
    submit(&host, &memory, &steps[8..]).expect("submit");
    let red = |index| target(&host, &memory, index).iter().all(|it| it[0] == 255);
    let none = |index| target(&host, &memory, index).iter().all(|it| it[0] == 0);
    assert!(red(4), "depth 1, before it was cleared again");
    assert!(none(2), "depth 0, after it");
}

/// Depth tests see the depth that the draws before them wrote, in their order.
#[test]
fn depth_tests_see_the_draws_before_them() {
    let Some((host, memory)) = host() else { return };
    let half = SIDE / 2;
    let mut clear = state(color(0));
    clear.extend(with_depth(1, Some(1f32.to_bits())));
    clear.extend(flat(0, [0, SIDE], BLUE, 0.0));
    let mut tested = state(color(0));
    tested.extend(with_depth(1, None));
    // Less, with writes.
    tested.extend(set(0xa200, &[6 | 1 << 4]));
    let steps = [
        clear,
        tested,
        flat(0, [0, half], RED, 0.25),
        flat(0, [0, SIDE], GREEN, 0.5),
        // Behind both of them.
        flat(0, [0, SIDE], BLUE, 0.75),
    ];
    submit(&host, &memory, &steps).expect("submit");
    let found = target(&host, &memory, 0);
    columns(&found, &[(RED, half), (GREEN, SIDE)], "depth");
}

/// A refused draw stops the submit there. The draws and writes before it happened, nothing
/// after it did, and the next submit goes on.
#[test]
fn a_refused_draw_in_the_middle() {
    let Some((host, memory)) = host() else { return };
    let half = SIDE / 2;
    let label = |value| write(LABEL, &[value]);
    let steps = [
        state(color(0)),
        flat(0, [0, SIDE], RED, 0.0),
        flat(0, [0, half], GREEN, 0.0),
        label(1),
        sampled(0, color(0), (SIDE, SIDE), 10),
        label(2),
        flat(0, [0, SIDE], BLUE, 0.0),
    ];
    let error = submit(&host, &memory, &steps).expect_err("a stop");
    assert!(error.contains("samples its own target"), "{error}");
    assert_eq!(word(&memory, LABEL).expect("read"), 1);
    let found = target(&host, &memory, 0);
    columns(&found, &[(GREEN, half), (RED, SIDE)], "before the stop");
    let next = [state(color(0)), flat(0, [0, 8], BLUE, 0.0), label(3)];
    submit(&host, &memory, &next).expect("the next submit");
    let found = target(&host, &memory, 0);
    let wanted = [(BLUE, 8), (GREEN, half), (RED, SIDE)];
    columns(&found, &wanted, "the next submit");
    assert_eq!(word(&memory, LABEL).expect("read"), 3);
}

fn word(memory: &Memory, address: u64) -> Result<u32, RegistryError> {
    let mut bytes = [0; 4];
    memory.read(address, &mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}
