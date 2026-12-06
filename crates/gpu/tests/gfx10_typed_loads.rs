//! Typed buffer loads (`tbuffer_load_format_*`) and byte and short loads
//! (`buffer_load_ubyte`/`_sbyte`/`_ushort`/`_sshort`) on physical device `PSXRS_GPU_BUS`: 64
//! threads read elements at byte addresses of every alignment and store what they got,
//! through the check every dispatch needs. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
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
/// Thread x loads a byte at 3x + 1 and at 3x + 2 (zero- and sign-extended) and a short at
/// 5x + 1 and 5x + 3 (the same; every other one crosses a dword), and stores the four
/// dwords at byte 16x of the V# in s[4:7].
const SMALL: [u32; 17] = [
    0xd746_0001, // v_lshl_add_u32 v1, v0, 1, v0
    0x0401_0300,
    0xe020_1001, // buffer_load_ubyte v2, v1, s[0:3], 0 offen offset:1
    0x8000_0201,
    0xe024_1002, // buffer_load_sbyte v3, v1, s[0:3], 0 offen offset:2
    0x8000_0301,
    0xd746_0006, // v_lshl_add_u32 v6, v0, 2, v0
    0x0401_0500,
    0xe028_1001, // buffer_load_ushort v4, v6, s[0:3], 0 offen offset:1
    0x8000_0406,
    0xe02c_1003, // buffer_load_sshort v5, v6, s[0:3], 0 offen offset:3
    0x8000_0506,
    0x3412_0084, // v_lshlrev_b32 v9, 4, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe078_1000, // buffer_store_dwordx4 v[2:5], v9, s[4:7], 0 offen
    0x8001_0209,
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
fn expected(memory: &[u8], x: usize) -> Vec<u32> {
    let unorm = |at: usize| (f64::from(memory[at]) / 255.0) as f32;
    let snorm = |at: usize| {
        let value = i16::from_le_bytes([memory[at], memory[at + 1]]);
        (f64::from(value) / 32767.0).max(-1.0) as f32
    };
    let (first, second) = (3 * x, 5 * x + 1);
    let unorms = (0..4).map(|byte| unorm(first + byte));
    let snorms = [snorm(second), snorm(second + 2)];
    unorms.chain(snorms).map(f32::to_bits).collect()
}

/// What thread `x` stores from the byte and short loads, from the ISA's text.
fn expected_small(memory: &[u8], x: usize) -> Vec<u32> {
    let short = |at: usize| u16::from_le_bytes([memory[at], memory[at + 1]]);
    vec![
        u32::from(memory[3 * x + 1]),
        i32::from(memory[3 * x + 2] as i8) as u32,
        u32::from(short(5 * x + 1)),
        i32::from(short(5 * x + 3) as i16) as u32,
    ]
}

/// Runs `program` on the device and compares each thread's dwords from byte `stride` x on.
fn dispatched(program: &[u32], stride: usize, wanted: fn(&[u8], usize) -> Vec<u32>) {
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
    let code = program.iter().flat_map(|word| word.to_le_bytes()).collect();
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code,
        registers,
    };
    let module = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
    let buffers = module.resources().buffers.clone();
    let register = |binding: u32| {
        let index = buffers.iter().position(|it| it.binding == binding);
        buffers[index.expect("a buffer")].location.register
    };
    let loaded = source();
    let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &[0; 8], |inputs| {
        let mut memories = Vec::new();
        let mut bindings = Vec::new();
        for bound in &inputs.memory {
            memories.push(match register(bound.binding) {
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
        let stored = (inputs.memory.iter()).position(|bound| register(bound.binding) == 4);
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
        let expected = wanted(&loaded, x);
        let at = |channel: usize| stride * x + 4 * channel;
        let found: Vec<u32> = (0..expected.len())
            .map(|channel| {
                u32::from_le_bytes(
                    stored[at(channel)..at(channel) + 4]
                        .try_into()
                        .expect("a dword"),
                )
            })
            .collect();
        if found != expected {
            wrong += 1;
            println!("thread {x}: {found:08x?}, not {expected:08x?}");
        }
    }
    let untouched = stored[stride * THREADS..]
        .iter()
        .all(|byte| *byte == POISON);
    println!("{THREADS} threads: {wrong} wrong; past them untouched: {untouched}");
    assert_eq!(wrong, 0);
    assert!(untouched);
}

#[test]
fn typed_loads_read_every_alignment() {
    dispatched(&PROGRAM, 24, expected);
}

#[test]
fn byte_and_short_loads_read_every_alignment() {
    dispatched(&SMALL, 16, expected_small);
}
