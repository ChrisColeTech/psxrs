//! `v_readfirstlane_b32` of what lane 0 computed alone under `exec = -exec`, in a group of 16 x 16
//! with waves of 64, on the device (`shader`'s `lane_zero_program.rs`). The numbering of the
//! lanes of a 2D group (x first) is the translator's assumption (`translate/wave.rs`); this run
//! shows the device agrees with the module, not the console. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::lane_zero_program::{HEIGHT, WIDTH, binary, expected};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;

#[test]
fn lane_zero_of_each_wave_is_read_on_the_device() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&binary()).unwrap_or_else(|error| panic!("{error}"));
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
    let mut wrong = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (got, want) = (found[(x + WIDTH * y) as usize], expected(x, y));
            if got != want {
                wrong += 1;
                println!("({x}, {y}): {got:08x}, not {want:08x}");
            }
        }
    }
    println!("{} dwords, {wrong} wrong", WIDTH * HEIGHT);
    assert_eq!(wrong, 0);
}
