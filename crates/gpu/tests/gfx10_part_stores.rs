//! The sub-dword formatted stores of `shader`'s `part_program.rs` on the device: 8_UINT at byte
//! `t`, 16_UINT at byte `2 t` and 8_UINT at byte `2 t` for a group of 128, whose neighbours share
//! a dword, as two atomic updates (`And` with the inverted mask, `Or` with the element). Every
//! dword of the 512-byte binding against the elements' definition, the bytes between the elements
//! the poison they started as.
//! Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use gfx10_support::part_program::{self as part, BASE, BYTES, GROUP};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{BoundMemory, DispatchMemory, DispatchSize, MemoryRange, compile_dispatch};

const POISON: u8 = 0xcc;
/// A program, its format, the element's width and stride in bytes, and thread `t`'s value.
type Case = (&'static [u32], u32, (u32, u32), fn(u32) -> u32);
const RUNS: usize = 3;

/// One program on the device, `RUNS` times: the binding's dwords that differ from `wanted`.
fn wrong_dwords(device: &mut Compute, words: &[u32], format: u32, wanted: &[u32]) -> usize {
    let module = compile_dispatch(&part::binary(words, format)).unwrap_or_else(|e| panic!("{e}"));
    let user = part::user(format);
    let [buffer] = module.resources().buffers.as_slice() else {
        panic!("{:?}", module.resources().buffers);
    };
    let range = MemoryRange {
        address: u64::from(BASE),
        bytes: u64::from(BYTES),
    };
    let bindings = [BoundMemory {
        binding: buffer.binding,
        range,
    }];
    let others = dispatch::nothing_else();
    let mut wrong_total = 0;
    for run in 0..RUNS {
        let dispatch = DispatchMemory {
            first_group: [0; 3],
            size: DispatchSize::Groups([1; 3]),
            user_data: &user,
            bindings: &bindings,
            others: &others,
        };
        let approved = module.check(&dispatch, &mut |_| None).expect("a check");
        let after = approved.run(|inputs| {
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
        let after = after.expect("a dispatch");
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
            "format {format}, run {run}: {} wrong of {} dwords ({GROUP} threads)",
            wrong.len(),
            wanted.len()
        );
        for at in wrong.iter().take(8) {
            println!("  dword {at}: {:08x}, not {:08x}", found[*at], wanted[*at]);
        }
        wrong_total += wrong.len();
    }
    wrong_total
}

#[test]
fn elements_under_a_dword_agree_with_their_definition_on_the_device() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let mut wrong = 0;
    let cases: [Case; 3] = [
        (&part::BYTE_AT_THREAD, part::UINT8, (1, 1), |t| 3 * t),
        (&part::HALF_AT_TWICE_THREAD, part::UINT16, (2, 2), |t| {
            600 * t
        }),
        (&part::BYTE_AT_TWICE_THREAD, part::UINT8, (1, 2), |t| 3 * t),
    ];
    for (words, format, (width, stride), value) in cases {
        let wanted = part::expected(width, stride, value);
        wrong += wrong_dwords(&mut device, words, format, &wanted);
    }
    assert_eq!(wrong, 0);
}
