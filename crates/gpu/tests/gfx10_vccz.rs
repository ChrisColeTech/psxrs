//! `s_cbranch_vccz` where the lanes disagree, on the device: `shader`'s `vccz_program.rs`
//! (shaped like GTA VI's first dispatch, 373d02fd), each thread's two stored dwords against
//! the 64-lane interpreter, for VCC set in lanes 0-4, in every lane and in none. A program the
//! translator refuses is reported as refused. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::vccz_program::{self, ALL, NONE, SPLIT};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;

#[test]
fn a_vccz_branch_gives_what_the_console_gives() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let mut wrong_total = 0;
    for (case, compare) in [("lanes 0-4", SPLIT), ("every lane", ALL), ("no lane", NONE)] {
        let module = match compile_dispatch(&vccz_program::binary(compare)) {
            Ok(module) => module,
            Err(error) => {
                println!("{case}: refused: {error}");
                continue;
            }
        };
        let expected = vccz_program::expected(compare);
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
            let got = [found[12 * thread], found[12 * thread + 1]];
            if got != *want {
                wrong.push((thread, got, *want));
            }
        }
        println!("{case}: 64 threads, {} wrong", wrong.len());
        for (thread, got, want) in wrong.iter().take(4) {
            println!("  thread {thread}: v1, v2 = {got:x?}, not {want:x?}");
        }
        wrong_total += wrong.len();
    }
    assert_eq!(wrong_total, 0);
}
