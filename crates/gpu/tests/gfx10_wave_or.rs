//! A wave of 32's OR over its lanes, and scalars that follow the wave, on the device:
//! `shader`'s `or_program.rs` (GTA VI's shape, in a loop that lanes leave by EXEC, with the
//! loop's turn counter read after it; and a scalar written in a block some lanes run), groups
//! of 32 and 64 threads, every stored dword against the ISA's answer. The module ORs a row
//! with `OpGroupNonUniformBitwiseOr`, guards scalar writes with `OpGroupNonUniformAny`, and
//! declares maximal reconvergence. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::or_program;
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 5;
/// One wave, and two (each thread's 12 dwords fit the test's buffer up to 85 threads).
const GROUPS: [u32; 2] = [32, 64];

#[test]
fn a_wave_or_gives_what_the_console_gives() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let (mut dwords, mut wrong_total) = (0, 0);
    let cases = GROUPS.into_iter().flat_map(|threads| {
        let looped = (or_program::binary(threads), or_program::expected(threads));
        [
            ("the loop", threads, looped),
            ("a block", threads, or_program::branch(threads)),
        ]
    });
    for (case, threads, (binary, expected)) in cases {
        let module = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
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
            for (index, want) in expected.iter().enumerate() {
                let want = want.unwrap_or(0xcccc_cccc);
                dwords += 1;
                if found[index] != want {
                    wrong.push((index, found[index], want));
                }
            }
            let past = found[expected.len()..]
                .iter()
                .filter(|word| **word != 0xcccc_cccc)
                .count();
            println!(
                "{case}, {threads} threads, run {run}: {} dwords, {} wrong, {past} written past",
                expected.len(),
                wrong.len()
            );
            for (index, found, want) in wrong.iter().take(8) {
                let (thread, register) = (index / 12, index % 12);
                println!("  thread {thread} dword {register}: {found:08x}, not {want:08x}");
            }
            wrong_total += wrong.len();
            assert_eq!(past, 0);
        }
    }
    println!("{dwords} dwords, {wrong_total} wrong");
    assert_eq!(wrong_total, 0);
}
