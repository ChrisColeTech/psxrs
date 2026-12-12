#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): scenes from fixed seeds on physical device 1, before and after
//! measuring starts. Every pixel, all of guest memory, the events and the errors must be the
//! same. It prints the lines of the measured scenes.

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use std::collections::BTreeSet;

use batch::{Random, memory, pixels, steps};
use gpu::{Host, HostOptions, start_measuring, take_measures};
use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess};
use scene::{BASE, Memory, SCREEN, VERTEX, operation, place};

const SCENES: u64 = 20;
const DRAWS: u32 = 40;
/// Where the command buffers are, after everything that they read or write.
const COMMANDS: u64 = BASE + 0x4_0000;

type Ran = Result<Vec<GraphicsEvent>, String>;

/// Runs a scene in one submit of two buffers, and then a submit that stops in its second.
/// Answers with what they returned, guest memory, and the pixels.
fn run(host: &Host, seed: u64) -> ([Ran; 2], Vec<u8>, Vec<u8>) {
    let mut random = Random(seed);
    let memory = memory(&mut random);
    let mut steps = steps(&mut random, DRAWS, true);
    // An end of pipe that only raises the interrupt.
    steps.push(operation(0x47, &[0x504, 0, 1 << 24, 0, 0]));
    let (first, second) = steps.split_at(steps.len() / 2);
    let ran = submit(host, &memory, [&first.concat(), &second.concat()]);
    let stop = [first[0].clone(), operation(0x99, &[0])].concat();
    let stopped = submit(host, &memory, [&first.concat(), &stop]);
    let mut held = vec![0; (COMMANDS - BASE) as usize];
    memory.read(BASE, &mut held).expect("guest memory");
    ([ran, stopped], held, pixels(host, &memory))
}

fn submit(host: &Host, memory: &Memory, [first, second]: [&[u32]; 2]) -> Ran {
    let (address, bytes) = (0, 0);
    let none = CommandBuffer { address, bytes };
    let after = COMMANDS + first.len() as u64 * 4;
    let buffers = [
        (place(memory, COMMANDS, first), none),
        (place(memory, after, second), none),
    ];
    let ran = host.submit(&buffers, memory);
    ran.map_err(|error| error.to_string())
}

/// Fills the target with the colour in a constant buffer, and answers its pixels.
fn buffer(host: &Host) -> Vec<[u8; 3]> {
    const COLOR: u64 = BASE + 0x3000;
    let program = [
        0xc282_0100, // s_buffer_load_dwordx4 s[4:7], s[0:3], 0
        0x7e00_0204, // v_mov_b32 v0, s4
        0x7e02_0205, // v_mov_b32 v1, s5
        0x7e04_0206, // v_mov_b32 v2, s6
        0x7e06_0207, // v_mov_b32 v3, s7
        0xf800_180f, // exp mrt0 v0, v1, v2, v3 done vm
        0x0302_0100,
        0xbf81_0000, // s_endpgm
    ];
    let memory = Memory::new(0x10_0000);
    memory.floats(COLOR, &[1.0, 0.0, 1.0, 1.0]);
    let view = [COLOR as u32, 16 << 16, 1, 0xfac | 7 << 12 | 14 << 15];
    scene::draw_programs(host, &memory, SCREEN, (&VERTEX, &[]), (&program, &view));
    scene::screen(host, &memory)
}

#[test]
fn measuring_changes_nothing_that_is_drawn_or_returned() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = || Host::create(HostOptions::default()).expect("host");
    let scenes = |host: &Host| (0..SCENES).map(|seed| run(host, seed)).collect::<Vec<_>>();
    let off = host();
    println!("graphics: {}", off.describe().expect("describe"));
    let before = scenes(&off);
    // A host of its own: the scenes leave registers that this draw doesn't set.
    let filled = buffer(&host());
    let colors: BTreeSet<[u8; 3]> = filled.iter().copied().collect();
    assert_eq!(colors, BTreeSet::from([[255, 0, 255]]));
    assert_eq!(take_measures(), Vec::<String>::new(), "nothing is measured");
    start_measuring(true);
    let after = scenes(&host());
    assert!(filled == buffer(&host()), "the constant buffer's pixels");
    for (seed, (before, after)) in before.iter().zip(&after).enumerate() {
        assert!(before.0[0].as_ref().is_ok_and(|events| events.len() == 1));
        assert!(before.0[1].is_err(), "{:?}", before.0[1]);
        assert_eq!(before.0, after.0, "seed {seed}");
        assert!(before.1 == after.1, "seed {seed}: guest memory");
        assert!(before.2 == after.2, "seed {seed}: pixels");
    }
    let lines = take_measures();
    println!("{}", lines.join("\n"));
    let submits = format!("times: {} submits ", SCENES * 2 + 1);
    assert!(lines[0].starts_with(&submits), "{}", lines[0]);
    // The scenes read every other kind, and the last draw reads the one buffer.
    for kind in ["textures", "streams", "indices", "descriptors"] {
        let none = [format!(": 0 {kind} "), format!(", 0 {kind} ")];
        let counted = lines[2].contains(&format!(" {kind} "));
        let some = !none.iter().any(|none| lines[2].contains(none.as_str()));
        assert!(counted && some, "{kind}: {}", lines[2]);
    }
    assert!(lines[2].contains(", 1 buffers "), "{}", lines[2]);
}
