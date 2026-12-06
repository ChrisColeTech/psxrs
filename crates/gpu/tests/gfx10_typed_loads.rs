//! Typed buffer loads (`tbuffer_load_format_*`) on physical device `PSXRS_GPU_BUS`: 64 threads
//! read elements at byte addresses of every alignment and store what they got, through the
//! check every dispatch needs. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the
//! words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "compute/services/mod.rs"]
mod services;

use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{
    DispatchEntry, DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch,
};

/// Thread x loads `8_8_8_8_UNORM` at byte 3x and `16_16_SNORM` at byte 5x + 1 of the V# in
/// s[0:3], and stores the six channels at byte 24x of the one in s[4:7].
const PROGRAM: [u32; 17] = [
    0xd746_0001, // v_lshl_add_u32 v1, v0, 1, v0
    0x0401_0300,
    0xe9c3_1000, // tbuffer_load_format_xyzw v[2:5], v1, s[0:3], 0
    0x8000_0201, //   format:[BUF_FMT_8_8_8_8_UNORM] offen
    0xd746_0006, // v_lshl_add_u32 v6, v0, 2, v0
    0x0401_0500,
    0xe8c1_1001, // tbuffer_load_format_xy v[7:8], v6, s[0:3], 0
    0x8000_0706, //   format:[BUF_FMT_16_16_SNORM] offen offset:1
    0x3412_0083, // v_lshlrev_b32 v9, 3, v0
    0xd746_0009, // v_lshl_add_u32 v9, v0, 4, v9
    0x0425_0900,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe078_1000, // buffer_store_dwordx4 v[2:5], v9, s[4:7], 0 offen
    0x8001_0209,
    0xe074_1010, // buffer_store_dwordx2 v[7:8], v9, s[4:7], 0 offen offset:16
    0x8001_0709,
    0xbf81_0000, // s_endpgm
];
/// Eight user words and thread x.
const RESOURCES: u32 = 8 << 1;
const THREADS: usize = 64;
const POISON: u8 = 0xcc;

fn source() -> Vec<u8> {
    (0..dispatch::BUFFER_BYTES)
        .map(|at| (at.wrapping_mul(97) ^ at >> 3) as u8)
        .collect()
}

/// What thread `x` stores, from the ISA's conversions: `n / 255`, and `max(n / 32767, -1)`.
fn expected(memory: &[u8], x: usize) -> [u32; 6] {
    let unorm = |at: usize| (f64::from(memory[at]) / 255.0) as f32;
    let snorm = |at: usize| {
        let value = i16::from_le_bytes([memory[at], memory[at + 1]]);
        (f64::from(value) / 32767.0).max(-1.0) as f32
    };
    let (first, second) = (3 * x, 5 * x + 1);
    [
        unorm(first),
        unorm(first + 1),
        unorm(first + 2),
        unorm(first + 3),
    ]
    .into_iter()
    .chain([snorm(second), snorm(second + 2)])
    .map(f32::to_bits)
    .collect::<Vec<_>>()
    .try_into()
    .expect("six channels")
}

#[test]
fn typed_loads_read_every_alignment() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.workgroup_size = [THREADS as u32, 1, 1];
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    let code = PROGRAM.iter().flat_map(|word| word.to_le_bytes()).collect();
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code,
        registers,
    };
    let module = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
    let buffers = module.resources().buffers.clone();
    let loaded = source();
    let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &[0; 8], |inputs| {
        let mut memories = Vec::new();
        let mut bindings = Vec::new();
        for bound in &inputs.memory {
            let index = buffers.iter().position(|it| it.binding == bound.binding);
            let register = buffers[index.expect("a buffer")].location.register;
            memories.push(match register {
                0 => loaded.clone(),
                _ => vec![POISON; bound.range.bytes as usize],
            });
            bindings.push(Binding {
                binding: bound.binding,
                kind: Kind::Storage,
                memory: memories.len() - 1,
                offset: 0,
                bytes: bound.range.bytes,
            });
        }
        let stored = inputs.memory.iter().position(|bound| {
            let index = buffers.iter().position(|it| it.binding == bound.binding);
            buffers[index.expect("a buffer")].location.register == 4
        });
        (
            device.run(inputs.spirv, &bindings, &memories, inputs.groups),
            stored,
        )
    });
    let (after, stored) = after.expect("a checked dispatch");
    let after = after.expect("a dispatch");
    let stored = &after[stored.expect("the stored buffer")];
    let mut wrong = 0;
    for x in 0..THREADS {
        let found = std::array::from_fn::<u32, 6, _>(|channel| {
            let at = 24 * x + 4 * channel;
            u32::from_le_bytes(stored[at..at + 4].try_into().expect("a dword"))
        });
        if found != expected(&loaded, x) {
            wrong += 1;
            println!(
                "thread {x}: {found:08x?}, not {:08x?}",
                expected(&loaded, x)
            );
        }
    }
    let untouched = stored[24 * THREADS..].iter().all(|byte| *byte == POISON);
    println!("{THREADS} threads, 6 channels each: {wrong} wrong; past them untouched: {untouched}");
    assert_eq!(wrong, 0);
    assert!(untouched);
}
