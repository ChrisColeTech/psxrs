//! Buffer atomics on physical device `PSXRS_GPU_BUS`, through the check every dispatch needs:
//! 64 threads take numbers from a counter (`buffer_atomic_add ... glc`, s[0:3]), combine their
//! own numbers into eight words at offsets they load (`buffer_atomic_umin ... offen`, s[12:15]),
//! and read words back with `buffer_atomic_or ... glc` of 0 (s[16:19]); eight threads' offsets
//! are past the V#s' records, so the console drops their atomics and the `glc` one returns 0.
//! The three V#s name three buffers of the same contents (updates of two kinds may not share
//! one). Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words.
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

const PROGRAM: [u32; 18] = [
    0x3404_0082, // v_lshlrev_b32 v2, 2, v0
    0xe030_1000, // buffer_load_dword v3, v2, s[8:11], 0 offen
    0x8002_0302,
    0x7e02_0281, // v_mov_b32 v1, 1
    0xe0c8_4010, // buffer_atomic_add v1, off, s[0:3], 0 offset:16 glc
    0x8000_0100,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v1, v2, s[4:7], 0 offen
    0x8001_0102,
    0xe0d8_1000, // buffer_atomic_umin v0, v3, s[12:15], 0 offen
    0x8003_0003,
    0x7e0a_0280, // v_mov_b32 v5, 0
    0xe0e8_5020, // buffer_atomic_or v5, v3, s[16:19], 0 offen offset:32 glc
    0x8004_0503,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v5, v2, s[20:23], 0 offen
    0x8005_0502,
    0xbf81_0000, // s_endpgm
];
/// Twenty-four user words and thread x.
const RESOURCES: u32 = 24 << 1;
const USER_WORDS: usize = 24;
const THREADS: u32 = 64;
const COUNTER: u32 = 1000;
/// The threads from this one on load offsets past the records.
const OUTSIDE: u32 = 56;
const POISON: u8 = 0xcc;

/// The atomics' buffer: dword i is `0xffff_0000 | i`, the counter at dword 4.
fn atomics() -> Vec<u32> {
    let mut words: Vec<u32> = (0..dispatch::BUFFER_BYTES / 4)
        .map(|at| 0xffff_0000 | at)
        .collect();
    words[4] = COUNTER;
    words
}

/// Thread x's offset: one of the eight words from byte 64 on, or past the records.
fn offset(x: u32) -> u32 {
    match x < OUTSIDE {
        true => 64 + 4 * (x % 8),
        false => 0x2000 + 4 * x,
    }
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn words(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks::<4>().0;
    chunks
        .iter()
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect()
}

#[test]
fn buffer_atomics_count_combine_and_drop_out_of_range() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let mut device = Compute::create(std::sync::Arc::new(context)).expect("a compute device");
    let mut registers = ShaderRegisters::compute(vec![0; USER_WORDS]);
    registers.workgroup_size = [THREADS, 1, 1];
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: bytes(&PROGRAM),
        registers,
    };
    let module = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
    let buffers = module.resources().buffers.clone();
    let register = |binding: u32| {
        let index = buffers.iter().position(|it| it.binding == binding);
        buffers[index.expect("a buffer")].location.register
    };
    let offsets: Vec<u32> = (0..dispatch::BUFFER_BYTES / 4).map(offset).collect();
    let user_data = [0; USER_WORDS];
    let after = dispatch::run(
        &module,
        DispatchSize::Groups([1; 3]),
        &user_data,
        |inputs| {
            let mut memories = Vec::new();
            let mut bindings = Vec::new();
            for bound in &inputs.memory {
                memories.push(match register(bound.binding) {
                    0 | 12 | 16 => bytes(&atomics()),
                    8 => bytes(&offsets),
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
            // The V#s' words the module's range rule reads.
            if let Some(binding) = inputs.resources.words_binding {
                let words = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
                bindings.push(Binding {
                    binding,
                    kind: Kind::Uniform,
                    memory: memories.len(),
                    offset: 0,
                    bytes: 4 * inputs.words.len() as u64,
                });
                memories.push(words);
            }
            let at = |wanted| (inputs.memory.iter()).position(|it| register(it.binding) == wanted);
            let ran = device.run(inputs.spirv, &bindings, &memories, inputs.groups);
            (ran, [0, 4, 12, 16, 20].map(at))
        },
    );
    let (ran, places) = after.expect("a checked dispatch");
    let after = ran.expect("a dispatch");
    let [counted, stored, least, read, found] =
        places.map(|at| words(&after[at.expect("a binding")]));
    let mut wrong = 0;
    // Every thread took one number, each number once.
    let mut taken: Vec<u32> = stored[..THREADS as usize].to_vec();
    taken.sort_unstable();
    let numbers: Vec<u32> = (COUNTER..COUNTER + THREADS).collect();
    wrong += usize::from(taken != numbers);
    // The counter moved by one a thread; each of the eight words is the least thread number
    // in range that hit it; `or` 0 changed nothing.
    let mut counter = atomics();
    counter[4] = COUNTER + THREADS;
    let mut minimums = atomics();
    for (word, least) in minimums[16..24].iter_mut().zip(0..) {
        *word = least;
    }
    for (name, found, expected) in [
        ("counter", &counted, counter),
        ("minimums", &least, minimums),
        ("read", &read, atomics()),
    ] {
        for (at, (found, wanted)) in found.iter().zip(&expected).enumerate() {
            if found != wanted {
                wrong += 1;
                println!("{name} dword {at}: {found:08x}, not {wanted:08x}");
            }
        }
    }
    // `or` 0 read the word 32 bytes on, or 0 when the console drops it.
    for x in 0..THREADS {
        let wanted = match x < OUTSIDE {
            true => 0xffff_0000 | (24 + x % 8),
            false => 0,
        };
        let found = found[x as usize];
        if found != wanted {
            wrong += 1;
            println!("thread {x}: or read {found:08x}, not {wanted:08x}");
        }
    }
    let past = |words: &[u32]| {
        words[THREADS as usize..]
            .iter()
            .all(|it| *it == 0xcccc_cccc)
    };
    let untouched = past(&stored) && past(&found);
    let counter = counted[4];
    println!("{THREADS} threads: {wrong} wrong; counter {counter}; past the stores: {untouched}");
    assert_eq!(wrong, 0);
    assert!(untouched);
}
