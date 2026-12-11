//! A lane mask read as words, on the device (`shader`'s `elect_program.rs`): the lowest lane of a
//! mask, its one-hot mask read back as a mask, EXEC negated; waves of 32 and 64, groups of one
//! and two waves, masks of several lanes, one and none, every stored dword against the ISA's
//! answer. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::elect_program::{binary, expected};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 3;
/// Wave size and group size (each thread's 12 dwords fit the test's buffer up to 85 threads: a
/// wave of 64 is one wave, which is two subgroups).
const CASES: [(u32, u32); 3] = [(32, 32), (32, 64), (64, 64)];
/// Several lanes, one lane, none.
const LIMITS: [u32; 3] = [2, 6, 7];

#[test]
fn an_elected_lane_is_the_one_the_console_elects() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let (mut dwords, mut wrong_total) = (0, 0);
    for (wave, threads) in CASES {
        for limit in LIMITS {
            let module = compile_dispatch(&binary(wave, threads, limit));
            let module = module.unwrap_or_else(|error| panic!("{error}"));
            let expected = expected(wave, threads, limit);
            for run in 0..RUNS {
                let after =
                    dispatch::run(&module, DispatchSize::Groups([1; 3]), &[0; 4], |inputs| {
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
                for (index, want) in expected.iter().enumerate() {
                    let want = want.unwrap_or(0xcccc_cccc);
                    dwords += 1;
                    if found[index] != want {
                        wrong.push((index, found[index], want));
                    }
                }
                println!(
                    "wave {wave}, {threads} threads, limit {limit}, run {run}: {} wrong",
                    wrong.len()
                );
                for (index, found, want) in wrong.iter().take(8) {
                    let (thread, register) = (index / 12, index % 12);
                    println!("  thread {thread} dword {register}: {found:08x}, not {want:08x}");
                }
                wrong_total += wrong.len();
            }
        }
    }
    println!("{dwords} dwords, {wrong_total} wrong");
    assert_eq!(wrong_total, 0);
}
