//! `s_cbranch_vccz` where the lanes may disagree, on the device: `shader`'s `vccz_program.rs`
//! (shaped like GTA VI's first dispatch, 373d02fd), each thread's two stored dwords against
//! the console's (the 64-lane interpreter's rule), in waves of 32 (a vote over the subgroup)
//! and of 64 (the two subgroups' votes combined through shared memory), with VCC set in one
//! half, the other, both, every lane and none; and GTA VI's `s_orn2_b64 vcc, vcc, exec` shape,
//! where lanes that are off set VCC. 5 runs each. Opt-in: `PSXRS_VULKAN=1` (and
//! `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::vccz_program;
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
const RUNS: usize = 5;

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
    let (mut dwords, mut wrong_total) = (0, 0);
    let mut cases = Vec::new();
    for wave in [32, 64] {
        for (case, compare) in vccz_program::CASES {
            let binary = vccz_program::binary(compare, wave as u32);
            let label = format!("waves of {wave}, VCC in {case}");
            cases.push((label, binary, vccz_program::expected(compare, wave)));
        }
    }
    for (scc_set, narrow) in [(false, false), (true, false), (false, true), (true, true)] {
        let (binary, expected) = vccz_program::orn2(scc_set, narrow);
        let label = format!("lanes 40-63 off, SCC {scc_set}, EXEC narrowed {narrow}");
        cases.push((label, binary, expected));
    }
    for (case, binary, expected) in cases {
        {
            let module = compile_dispatch(&binary);
            let module = module.unwrap_or_else(|error| panic!("{case}: {error}"));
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
                for (thread, want) in expected.iter().enumerate() {
                    let got = [found[12 * thread], found[12 * thread + 1]];
                    dwords += 2;
                    if got != *want {
                        wrong.push((thread, got, *want));
                    }
                }
                if run == 0 || !wrong.is_empty() {
                    println!("{case}, run {run}: {} wrong", wrong.len());
                }
                for (thread, got, want) in wrong.iter().take(4) {
                    println!("  thread {thread}: v1, v2 = {got:x?}, not {want:x?}");
                }
                wrong_total += wrong.len();
            }
        }
    }
    println!("{dwords} dwords, {wrong_total} wrong");
    assert_eq!(wrong_total, 0);
}
