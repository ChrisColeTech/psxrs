//! The two-exit uneven loop of `shader`'s `loop_exits_program.rs` on the device: the top of the
//! turn leaves by `s_cbranch_execz`, the end by the fall-through of `s_cbranch_execnz`, two
//! waves of 64 whose threads leave by different exits at different turns, and a store after the
//! loop that the early leavers must make; every dword of the buffer against the ISA's model.
//! Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::loop_bcnt_program::{COUNTER, GROUP};
use gfx10_support::loop_exits_program::{binary, expected};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 3;

#[test]
fn threads_leaving_by_either_exit_agree_with_the_isa_on_the_device() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&binary()).unwrap_or_else(|error| panic!("{error}"));
    let poison = u32::from_le_bytes([POISON; 4]);
    let (stores, added) = expected();
    let mut wanted = vec![poison; 1024];
    for (place, value) in stores.iter().flatten() {
        wanted[(place / 4) as usize] = *value;
    }
    wanted[(COUNTER / 4) as usize] = poison.wrapping_add(added);
    let mut wrong_total = 0;
    for run in 0..RUNS {
        let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &[0; 4], |inputs| {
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
            // The V#'s words the module's range rule reads.
            if let Some(binding) = inputs.resources.words_binding {
                let words = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
                bindings.push(Binding {
                    binding,
                    kind: Kind::Uniform,
                    memory: 1,
                    offset: 0,
                    bytes: 4 * inputs.words.len() as u64,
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
        let wrong: Vec<_> = (0..wanted.len().min(found.len()))
            .filter(|at| found[*at] != wanted[*at])
            .collect();
        println!(
            "run {run}: {} wrong of {} dwords ({GROUP} threads)",
            wrong.len(),
            wanted.len()
        );
        for at in wrong.iter().take(8) {
            println!("  dword {at}: {:08x}, not {:08x}", found[*at], wanted[*at]);
        }
        wrong_total += wrong.len();
    }
    assert_eq!(wrong_total, 0);
}
