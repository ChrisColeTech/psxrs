//! `s_bcnt1_i32_b64` of a mask read in a block narrower than the mask, on the device (`shader`'s
//! `bcnt_program.rs`): two waves of 64, the count of each wave's lane 63 against the ISA's.
//! Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::bcnt_program::{GROUP, binary, expected};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 3;

#[test]
fn a_mask_counted_by_a_narrower_block_agrees_with_the_isa_on_the_device() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&binary()).unwrap_or_else(|error| panic!("{error}"));
    let mut wrong_total = 0;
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
        let wrong: Vec<_> = (0..GROUP)
            .filter(|t| found[*t as usize] != expected(*t))
            .map(|t| (t, found[t as usize], expected(t)))
            .collect();
        println!("run {run}: {} wrong of {GROUP}", wrong.len());
        for (thread, found, want) in wrong.iter().take(8) {
            println!("  thread {thread}: {found:08x}, not {want:08x}");
        }
        wrong_total += wrong.len();
    }
    assert_eq!(wrong_total, 0);
}
