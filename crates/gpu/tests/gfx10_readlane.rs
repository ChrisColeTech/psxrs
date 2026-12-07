//! `v_readlane_b32` of a value that differs between lanes on the device (GTA VI's `60711e70`):
//! `shader`'s `readlane_program.rs`, a group of 64 threads in waves of 32 and of 64, each thread
//! storing the four words it read from lanes of its wave, against what the console gives
//! (the wave's own lanes' 3 * thread + 1). In a wave of 64 the module reads the half that has
//! the lane through a `Workgroup` array between two barriers. Opt-in: `PSXRS_VULKAN=1` (and
//! `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::readlane_program;
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 5;
/// Each thread's twelve dwords (`PLACE`), of which four are stored.
const STRIDE: usize = 12;

#[test]
fn a_lane_read_gives_what_the_console_gives() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let (mut dwords, mut wrong_total) = (0, 0);
    for wave in [32usize, 64] {
        let binary = readlane_program::binary(wave as u32);
        let module = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
        let expected = readlane_program::expected(wave);
        for run in 0..RUNS {
            let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &[0; 4], |inputs| {
                let [buffer] = inputs.memory.as_slice() else {
                    panic!("{:?}", inputs.memory);
                };
                let bytes = buffer.range.bytes;
                let bindings = [Binding {
                    binding: buffer.binding,
                    kind: Kind::Storage,
                    memory: 0,
                    offset: 0,
                    bytes,
                }];
                let memories = [vec![POISON; bytes as usize]];
                device.run(inputs.spirv, &bindings, &memories, inputs.groups)
            });
            let after = after.expect("a checked dispatch").expect("a dispatch");
            let found: Vec<u32> = after[0]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            let mut wrong = Vec::new();
            for (thread, want) in expected.iter().enumerate() {
                for (index, want) in want.iter().enumerate() {
                    dwords += 1;
                    let got = found[STRIDE * thread + index];
                    if got != *want {
                        wrong.push((thread, index, got, *want));
                    }
                }
            }
            println!("waves of {wave}, run {run}: {} wrong", wrong.len());
            for (thread, index, got, want) in wrong.iter().take(8) {
                println!("  thread {thread} word {index}: {got:08x}, not {want:08x}");
            }
            wrong_total += wrong.len();
        }
    }
    println!("{dwords} dwords, {wrong_total} wrong");
    assert_eq!(wrong_total, 0);
}
