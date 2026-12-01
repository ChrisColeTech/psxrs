//! WIP, not for merging: a load after a store, on physical device 1. A translator without the
//! order check (`bc6c5c6`) compiles it, and its module should load before it stores. With the
//! check (`8e03cfd`) it is refused by name. Not run yet. Opt-in: `PSXRS_VULKAN=1`.
//! `llvm-mc -mcpu=bonaire` assembled the words, but for the last store's offset field.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "compute/services/mod.rs"]
mod services;

use constants::PHYSICAL_DEVICE_INDEX;
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

const THREADS: usize = 64;
const OLD: u32 = 0x0101_0101;
const STORED: u32 = 7;
const CODE: [u32; 9] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0x7e04_0287, // v_mov_b32 v2, 7
    0xe070_1000, // buffer_store_dword v2, v1, s[0:3], 0 offen
    0x8000_0201,
    0xe030_1000, // buffer_load_dword v3, v1, s[0:3], 0 offen
    0x8000_0301,
    0xe070_1100, // buffer_store_dword v3, v1, s[0:3], 0 offen offset:256
    0x8000_0301,
    0xbf81_0000, // s_endpgm
];

#[test]
fn a_load_after_a_store_reads_the_stored_value_or_is_refused() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let compiled = compile(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: CODE.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::compute(vec![0; 4]),
    });
    let program = match compiled {
        Ok(program) => program,
        Err(error) => {
            let error = error.to_string();
            assert!(error.contains("load after a store"), "{error}");
            println!("refused by name: {error}");
            return;
        }
    };
    let context = Context::create(PHYSICAL_DEVICE_INDEX).expect("physical device 1");
    println!("{}", context.device_name().expect("a device name"));
    let mut device = Compute::create(context).expect("a compute device");
    let plan = &program.resources;
    let [buffer] = plan.buffers.as_slice() else {
        panic!("{:?}", plan.buffers);
    };
    assert_eq!(plan.words_binding, None);
    // What the threads store and load, then what they loaded.
    let memory: Vec<u8> = [OLD; 2 * THREADS]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    let binding = Binding {
        binding: buffer.binding,
        kind: Kind::Storage,
        memory: 0,
        offset: 0,
        bytes: memory.len() as u64,
    };
    let after = device.run(&program.spirv, &[binding], &[memory], [1; 3]);
    let after = after.expect("a dispatch");
    let words = after[0].as_chunks::<4>().0.iter();
    let words: Vec<u32> = words.map(|bytes| u32::from_le_bytes(*bytes)).collect();
    let (stored, loaded) = words.split_at(THREADS);
    let count = |words: &[u32], value| words.iter().filter(|word| **word == value).count();
    println!(
        "{} of {THREADS} stored; loaded: {} new, {} old",
        count(stored, STORED),
        count(loaded, STORED),
        count(loaded, OLD)
    );
    assert_eq!(count(loaded, STORED), THREADS, "{loaded:x?}");
}
