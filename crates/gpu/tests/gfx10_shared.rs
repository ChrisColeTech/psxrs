//! The group's shared memory on the device: `shader`'s LDS program (`shared_program.rs`), one
//! group of 64 threads, against the 64-lane interpreter, every stored dword. On a device whose
//! subgroups are 32 lanes the group is two of them, so the lockstep rule's barriers are what
//! keeps the lanes' accesses in the console's order. Opt-in: `PSXRS_VULKAN=1` (and
//! `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::shared_program::{self, RESOURCES};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 20;

#[test]
fn shared_memory_gives_what_the_console_gives() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&shared_program::binary(RESOURCES));
    let module = module.unwrap_or_else(|error| panic!("{error}"));
    let expected = shared_program::expected();
    // Runs again and again: a missing barrier shows as a race only now and then.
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
            .filter(|index| found[*index] != expected[*index])
            .collect();
        let past = found[expected.len()..]
            .iter()
            .filter(|word| **word != 0xcccc_cccc)
            .count();
        if run == 0 || !wrong.is_empty() {
            println!(
                "run {run}: {} dwords, {} wrong, {past} written past them",
                expected.len(),
                wrong.len()
            );
        }
        if let Some(first) = wrong.first() {
            let (found, expected) = (found[*first], expected[*first]);
            panic!("run {run}: dword {first} holds {found:08x}, not {expected:08x}");
        }
        assert_eq!(past, 0);
    }
    println!("{RUNS} runs, every dword as the interpreter gives it");
}
