//! `v_readfirstlane_b32` on physical device 1: each accepted shape as a group of 64 threads,
//! whose results must be what a 64-lane interpreter gives its lanes. The device's subgroups
//! can be any size. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use constants::PHYSICAL_DEVICE_INDEX;
use gfx10_support::lane_masks::inputs;
use gfx10_support::lane_shapes::{PROLOGUE, SHAPES, Shape};
use gfx10_support::wave::{LANES, Wave};
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::gfx10::WaveSize;
use shader::{
    DispatchModule, DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch, disassemble_gfx10,
};

/// v_lshlrev_b32 v10, 2, v0; buffer_store_dword v9, v10, s[4:7], 0 offen; s_endpgm
const STORE: [u32; 4] = [0x3414_0082, 0xe070_1000, 0x8001_090a, 0xbf81_0000];
/// The shape's four words, then the V#.
const USER_WORDS: usize = 8;
const POISON: u8 = 0xcc;

fn translated(shape: &Shape) -> DispatchModule {
    let words = [&PROLOGUE[..], shape.words, &STORE].concat();
    let program = compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::compute(vec![0; USER_WORDS]),
    });
    program.unwrap_or_else(|error| panic!("{}: {error}", shape.name))
}

fn interpreted(shape: &Shape, input: &[u32]) -> Vec<u32> {
    let words = [&PROLOGUE[..], shape.words].concat();
    let code: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(input);
    wave.run(&decoded);
    wave.register(9).to_vec()
}

fn run(device: &mut Compute, program: &DispatchModule, input: &[u32; 4]) -> Vec<u32> {
    let mut user_data = [0; USER_WORDS];
    user_data[..4].copy_from_slice(input);
    let one = DispatchSize::Groups([1; 3]);
    let after = dispatch::run(program, one, &user_data, |inputs| {
        let [buffer] = inputs.memory.as_slice() else {
            panic!("{:?}", inputs.memory);
        };
        let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let binding = |binding, kind, memory, bytes| Binding {
            binding,
            kind,
            memory,
            offset: 0,
            bytes,
        };
        let results = vec![POISON; buffer.range.bytes as usize];
        let words_binding = inputs.resources.words_binding.expect("a word block");
        let bindings = [
            binding(buffer.binding, Kind::Storage, 0, buffer.range.bytes),
            binding(words_binding, Kind::Uniform, 1, words.len() as u64),
        ];
        device.run(inputs.spirv, &bindings, &[results, words], inputs.groups)
    });
    let after = after.expect("a checked dispatch").expect("a dispatch");
    let mut dwords = after[0].as_chunks::<4>().0.iter();
    let lanes = dwords.by_ref().take(LANES);
    let lanes = lanes.map(|bytes| u32::from_le_bytes(*bytes)).collect();
    assert!(dwords.all(|bytes| *bytes == [POISON; 4]), "past the lanes");
    lanes
}

#[test]
fn an_accepted_shape_gives_every_thread_its_lanes_value() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create(PHYSICAL_DEVICE_INDEX).expect("physical device 1");
    let name = context.device_name().expect("a device name");
    let driver = context.properties.driver_version;
    println!("physical device {PHYSICAL_DEVICE_INDEX}, {name}, driver {driver}");
    let mut device = Compute::create(context).expect("a compute device");
    let mut failures = Vec::new();
    for shape in SHAPES.iter().filter(|shape| shape.accepted) {
        let program = translated(shape);
        let (mut threads, mut wrong) = (0, 0);
        for input in inputs() {
            let expected = interpreted(shape, &input);
            let found = run(&mut device, &program, &input);
            assert_eq!(found.len(), expected.len());
            threads += found.len();
            let pairs = found.iter().zip(&expected);
            wrong += pairs.filter(|(found, expected)| found != expected).count();
        }
        println!("{}: {threads} threads, {wrong} wrong", shape.name);
        if wrong > 0 {
            failures.push(shape.name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
