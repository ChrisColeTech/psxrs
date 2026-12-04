#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): on the `PSXRS_GPU_BUS` card, through `gpu::Host`, a label is written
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

/// The scene's memory, with each value written to the label and the counts at its write.
struct Watched<'a>(&'a Memory, Mutex<Vec<(u32, (u64, u64))>>);

impl GuestAccess for Watched<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.0.read(address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        if address == LABEL {
            let value = u32::from_le_bytes(bytes[..4].try_into().expect("a word"));
            self.1.lock().expect("counts").push((value, counts()));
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
    // The writes keep packet order. Draws are recorded on the recorder's thread (docs/12 F4),
    // so how many were recorded at a write isn't fixed; the batches sent are.
    let values: Vec<u32> = seen.iter().map(|(value, _)| *value).collect();
    assert_eq!(values, [1, 2, 3, 3]);
    let batches: Vec<u64> = seen.iter().map(|(_, (_, batches))| *batches).collect();
    // The end of pipe sends the first two draws' batch. The data write sends nothing. The
    // first end of shader sends the third draw's; the second has nothing new to send, and the
    // buffer's end sends the fourth's. Both end-of-shader writes land at the buffer's end.
    assert_eq!(batches, [1, 0, 2, 0]);
    let (left, after) = counts();
    let drawn: u64 = seen.iter().map(|(_, (draws, _))| *draws).sum();
    assert_eq!((drawn + left, after), (4, 0));
    // Every batch ended with the submit, so a flip has none to end.
    let frame = pixels_of(&host, &memory, 3);
    assert_eq!(counts(), (0, 0));
    assert!(frame.iter().all(|value| *value == 127 || *value == 128));
}
