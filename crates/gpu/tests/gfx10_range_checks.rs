//! Every V# the dispatch check takes for `shader`'s store program
//! (`gfx10_support/range_program.rs`, `shader gfx10_range_checks`): each stride and range
//! check that keeps its 64 stores inside the buffer, run on the device. Each thread's dword
//! holds its number, and nothing past the stores changes. (A store the V# would drop never
//! reaches the device: the check refuses a dispatch that may make one.) Opt-in:
//! `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::range_program::{self, STORED_BYTES, THREADS, records};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;

#[test]
fn every_taken_range_check_and_stride_stores_where_the_program_says() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let module = compile_dispatch(&range_program::binary(false)).expect("compiles");
    let mut taken = 0;
    // Strides 0 and the one after the first record (check 0 keeps the access in its record).
    for stride in [0, 1, 4, 16] {
        for check in 0..=3 {
            let count = records(stride, check, dispatch::BUFFER_BYTES);
            let shape = (stride, check, count);
            let size = DispatchSize::Groups([1; 3]);
            let after = dispatch::run_shaped(&module, size, &[0; 4], shape, |inputs| {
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
            let Ok(after) = after else {
                continue;
            };
            let after = after.expect("a dispatch");
            let found: Vec<u32> = after[0]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            let stored = (STORED_BYTES / 4) as usize;
            let right = (0..stored).all(|index| found[index] == index as u32);
            let kept = found[stored..].iter().all(|word| *word == 0xcccc_cccc);
            assert!(
                right && kept,
                "stride {stride}, check {check}: {:x?}",
                &found[..8]
            );
            taken += 1;
        }
    }
    println!("{taken} V#s taken and stored right of {THREADS} threads");
    assert!(taken >= 10);
}
