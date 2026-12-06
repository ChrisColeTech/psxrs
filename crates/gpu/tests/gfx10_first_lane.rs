//! `v_readfirstlane_b32` of a value that differs between lanes, on the device: `shader`'s
//! first-lane program (`first_lane_program.rs`), waves of 32 with lanes 0 to 7 off, one group
//! of 64 threads; and waves of 64 with every lane on, one group of 128 (each wave reads its
//! lane 0, `lanes/first.rs`). Every stored dword is checked against the first lane that is on.
//! Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::first_lane_program::{self, GROUP, GROUP_ALL_ON};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, ShaderBinary, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 5;

/// Runs `binary` as one group `RUNS` times and compares every thread's dword.
fn runs(binary: &ShaderBinary, expected: &[u32]) {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(binary).unwrap_or_else(|error| panic!("{error}"));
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
        let wrong: Vec<usize> = (0..expected.len())
            .filter(|i| found[*i] != expected[*i])
            .collect();
        let past = found[expected.len()..]
            .iter()
            .filter(|word| **word != 0xcccc_cccc)
            .count();
        println!(
            "run {run}: {} dwords, {} wrong, {past} written past them",
            expected.len(),
            wrong.len()
        );
        for index in wrong.iter().take(8) {
            println!(
                "  thread {index}: {:08x}, not {:08x}",
                found[*index], expected[*index]
            );
        }
        assert!(wrong.is_empty());
        assert_eq!(past, 0);
    }
    println!("{RUNS} runs, every thread read the first lane on in its wave");
}

#[test]
fn the_first_lane_on_gives_its_register() {
    let expected: Vec<u32> = (0..GROUP)
        .map(|thread| first_lane_program::expected(thread, 32))
        .collect();
    runs(&first_lane_program::binary(32), &expected);
}

#[test]
fn a_wave_of_64_with_every_lane_on_reads_its_lane_0() {
    let expected: Vec<u32> = (0..GROUP_ALL_ON)
        .map(first_lane_program::expected_all_on)
        .collect();
    runs(&first_lane_program::binary_all_on(), &expected);
}

#[test]
fn a_wave_of_64_reads_lane_0_as_lane_0_wrote_it() {
    let expected: Vec<u32> = (0..GROUP_ALL_ON)
        .map(first_lane_program::expected_restored)
        .collect();
    runs(&first_lane_program::binary_restored(), &expected);
}
