#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): on physical device 1, through `gpu::Host`, a label is written
//! only when the draws before it are done, and a flip finds nothing left to do. (One test: the
//! phase counts are the process's.)

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use std::sync::Mutex;

use batch::{LABEL, Random, memory, pixels_of, start};
use gpu::{Host, HostOptions, take_phases};
use os::{CommandBuffer, GraphicsHost, GuestAccess, RegistryError};
use scene::{BASE, Memory, operation, place};

/// How many draws were recorded, and how many batches finished, since this was last asked.
fn counts() -> (u64, u64) {
    let taken = take_phases();
    let count = |name| taken.iter().find(|it| it.0 == name).map(|it| it.1);
    let (draws, batches) = (count("draws"), count("batches"));
    (draws.expect("draws"), batches.expect("batches"))
}

/// The scene's memory, with the counts at each write to the label.
struct Watched<'a>(&'a Memory, Mutex<Vec<(u64, u64)>>);

impl GuestAccess for Watched<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.0.read(address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        if address == LABEL {
            self.1.lock().expect("counts").push(counts());
        }
        self.0.write(address, bytes)
    }
}

#[test]
fn a_label_is_written_after_its_draws_are_done() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = memory(&mut Random(1));
    let [first, second, third, fourth, ..] = &start()[..] else {
        panic!("four draws")
    };
    let label = LABEL as u32;
    let done = operation(0x47, &[0x504, label, 1 << 29, 1, 0]);
    let written = operation(0x37, &[0x500, label, 0, 2]);
    let shader_done = operation(0x48, &[0x2f, label, 2 << 29, 3]);
    let packets = [
        first.as_slice(),
        second,
        &done,
        third,
        &written,
        &shader_done,
        &shader_done,
        fourth,
    ];
    let commands = place(&memory, BASE + 0x4_0000, &packets.concat());
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let watched = Watched(&memory, Mutex::default());
    counts();
    let ran = host.submit(&[(commands, none)], &watched);
    ran.expect("submit");
    let seen = watched.1.into_inner().expect("counts");
    // The first two draws' batch is sent at the end of pipe, and its write waits: the third
    // draw is recorded, and the data write to the label waits for the batch (one wait) and
    // makes the end of pipe's write first. Then the data write, with nothing between. The end
    // of shader waits for both batches (the first one's fence has already signalled) before
    // its write; and nothing between that one and the last.
    assert_eq!(seen, [(3, 1), (0, 0), (0, 2), (0, 0)]);
    // The last draw's batch ended with the submit, so a flip has none to end.
    assert_eq!(counts(), (1, 1));
    let frame = pixels_of(&host, &memory, 3);
    assert_eq!(counts(), (0, 0));
    assert!(frame.iter().all(|value| *value == 127 || *value == 128));
}
