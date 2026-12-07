//! Shared memory each thread uses alone, on the device: `shader`'s uneven loop program
//! (`gfx10_support/thread_program.rs`), one group of 1024 threads whose loop trips differ,
//! every thread's stored sum against the arithmetic. A group barrier in the loop would never be
//! reached by every thread. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::thread_program::{self, GROUP};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 20;

#[test]
fn private_shared_memory_in_an_uneven_loop_gives_the_sums() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&thread_program::binary(&thread_program::WORDS));
    let module = module.unwrap_or_else(|error| panic!("{error}"));
    let expected: Vec<u32> = (0..GROUP).map(thread_program::expected).collect();
    for run in 0..RUNS {
        let size = DispatchSize::Groups([1; 3]);
        let after = dispatch::run(&module, size, &thread_program::user(), |inputs| {
            let [buffer] = inputs.memory.as_slice() else {
                panic!("{:?}", inputs.memory);
            };
            let bytes = buffer.range.bytes;
            let mut bindings = vec![Binding {
                binding: buffer.binding,
                kind: Kind::Storage,
                memory: 0,
                offset: 0,
                bytes,
            }];
            let mut memories = vec![vec![POISON; bytes as usize]];
            // The dispatch's words (the count) are a uniform block.
            if let Some(binding) = inputs.resources.words_binding {
                let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
                bindings.push(Binding {
                    binding,
                    kind: Kind::Uniform,
                    memory: 1,
                    offset: 0,
                    bytes: words.len() as u64,
                });
                memories.push(words);
            }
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
                "run {run}: {} sums, {} wrong, {past} past",
                expected.len(),
                wrong.len()
            );
        }
        if let Some(first) = wrong.first() {
            let (found, expected) = (found[*first], expected[*first]);
            panic!("run {run}: thread {first} stored {found:08x}, not {expected:08x}");
        }
        assert_eq!(past, 0);
    }
    println!("{RUNS} runs, every thread's sum as computed");
}
