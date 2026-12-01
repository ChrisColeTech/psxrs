#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): scenes from fixed seeds on physical device 1, before and after
//! measuring starts. Every pixel, all of guest memory, the events and the errors must be the
//! same. It prints the lines of the measured scenes.

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use batch::{Random, memory, pixels, steps};
use gpu::{Host, HostOptions, start_measuring, take_measures};
use os::{CommandBuffer, GraphicsEvent, GraphicsHost, GuestAccess};
use scene::{BASE, Memory, operation, place};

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
    assert_eq!(take_measures(), Vec::<String>::new(), "nothing is measured");
    start_measuring();
    let after = scenes(&host());
    for (seed, (before, after)) in before.iter().zip(&after).enumerate() {
        assert!(before.0[0].as_ref().is_ok_and(|events| events.len() == 1));
        assert!(before.0[1].is_err(), "{:?}", before.0[1]);
        assert_eq!(before.0, after.0, "seed {seed}");
        assert!(before.1 == after.1, "seed {seed}: guest memory");
        assert!(before.2 == after.2, "seed {seed}: pixels");
    }
    let lines = take_measures();
    println!("{}", lines.join("\n"));
    let submits = format!("times: {} submits ", SCENES * 2);
    assert!(lines[0].starts_with(&submits), "{}", lines[0]);
    // The scenes have draws with and without textures, streams and indices.
    for kind in ["textures", "streams", "indices", "buffers", "descriptors"] {
        let none = [format!(": 0 {kind} "), format!(", 0 {kind} ")];
        let counted = lines[2].contains(&format!(" {kind} "));
        let some = !none.iter().any(|none| lines[2].contains(none.as_str()));
        assert!(
            counted && (some || kind == "buffers"),
            "{kind}: {}",
            lines[2]
        );
    }
}
