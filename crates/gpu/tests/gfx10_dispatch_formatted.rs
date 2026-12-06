//! A formatted load in a dispatch (`shader::DispatchInputs::fetched`), run on the
//! `PSXRS_GPU_BUS` device: each thread loads element v0 with `buffer_load_format_x` and stores
//! it to its own dword. The module is compiled for the V#'s shape (as `dispatch/program.rs`
//! does), checked, and bound as `dispatch/device.rs` binds it: the load's binding a copy of
//! the bytes its memory names, at least a dword. For every format whose x is a whole 32-bit
//! word, at strides that put elements at every byte of a dword, with records past and short
//! of the threads, each stored dword is the element's first four bytes, or 0 out of range.
//! Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "compute/services/mod.rs"]
mod services;

use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::gfx10::BufferFormat;
use shader::{
    BufferShape, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, FetchedBuffer,
    Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const PROGRAM: [u32; 7] = [
    0xe000_2000, // buffer_load_format_x v1, v0, s[4:7], 0 idxen
    0x8001_0100,
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v1, v17, s[0:3], 0 offen
    0x8000_0111,
    0xbf81_0000, // s_endpgm
];
const RAW: u32 = 3 << 28;
const STORES: u32 = 0x10_0000;
const LOADED: u32 = 0x20_0000;
const THREADS: u32 = 64;
const POISON: u8 = 0xcc;

fn enabled() -> bool {
    let enabled = std::env::var("PSXRS_VULKAN").as_deref() == Ok("1");
    if !enabled {
        println!("skipped: set PSXRS_VULKAN=1");
    }
    enabled
}

fn device() -> Compute {
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    let name = context.device_name().expect("a device name");
    let (driver, bus) = (context.properties.driver_version, context.place.bus);
    println!("PCI bus {bus:02x}, {name}, driver {driver}");
    Compute::create(std::sync::Arc::new(context)).expect("a compute device")
}

/// Range check 1 (the index against the records), x from memory, the rest constants.
fn v_sharp(format: u32, stride: u32, records: u32) -> [u32; 4] {
    [
        LOADED,
        stride << 16,
        records,
        1 << 28 | format << 12 | 0xfac,
    ]
}

fn module(v_sharp: [u32; 4]) -> DispatchModule {
    let user = [
        STORES,
        0,
        THREADS * 4,
        RAW,
        v_sharp[0],
        v_sharp[1],
        v_sharp[2],
        v_sharp[3],
    ];
    let mut registers = ShaderRegisters::compute(user.to_vec());
    registers.workgroup_size = [THREADS, 1, 1];
    registers.wave_size = 32;
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, 0x90).expect("entry"));
    registers.buffer_shapes = vec![BufferShape::of(v_sharp).expect("a shape")];
    compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: PROGRAM.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
    .expect("compiles")
}

/// The stored dwords after one group loads through `v_sharp` from `guest` at `LOADED`.
fn run(device: &mut Compute, v_sharp: [u32; 4], guest: &[u8]) -> Vec<u32> {
    let module = module(v_sharp);
    let user = [
        STORES,
        0,
        THREADS * 4,
        RAW,
        v_sharp[0],
        v_sharp[1],
        v_sharp[2],
        v_sharp[3],
    ];
    let mut nothing = |_| None;
    let bindings = module.buffer_memory(&user, &mut nothing).expect("memory");
    let others = dispatch::nothing_else();
    let memory = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let approved = module.check(&memory, &mut nothing).expect("checked");
    let after = approved.run(|inputs| {
        let (mut bindings, mut memories) = (Vec::new(), Vec::new());
        for bound in &inputs.memory {
            let bytes = match inputs.fetched.iter().any(|it| it.0 == bound.binding) {
                true => {
                    let start = (bound.range.address - u64::from(LOADED)) as usize;
                    let mut bytes = guest[start..start + bound.range.bytes as usize].to_vec();
                    let reach = bytes.len() as u32;
                    bytes.resize(FetchedBuffer::binding_bytes(0, reach) as usize, 0);
                    bytes
                }
                false => vec![POISON; bound.range.bytes as usize],
            };
            bindings.push(Binding {
                binding: bound.binding,
                kind: Kind::Storage,
                memory: memories.len(),
                offset: 0,
                bytes: bytes.len() as u64,
            });
            memories.push(bytes);
        }
        let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let binding = inputs.resources.words_binding.expect("a word block");
        bindings.push(Binding {
            binding,
            kind: Kind::Uniform,
            memory: memories.len(),
            offset: 0,
            bytes: words.len() as u64,
        });
        memories.push(words);
        let stores = inputs
            .memory
            .iter()
            .position(|it| it.range.address == u64::from(STORES));
        let after = device.run(inputs.spirv, &bindings, &memories, inputs.groups);
        (
            stores.expect("the stores' memory"),
            after.expect("a dispatch"),
        )
    });
    let (stores, after) = after;
    let words = after[stores].as_chunks::<4>().0.iter();
    words.map(|word| u32::from_le_bytes(*word)).collect()
}

#[test]
fn every_whole_word_format_loads_through_a_dispatch() {
    if !enabled() {
        return;
    }
    let mut device = device();
    // Floats near 1.0, so that no word is a NaN a device may change.
    let guest: Vec<u8> = (0..4096u32)
        .flat_map(|at| (0x3f80_0000 + at * 13).to_le_bytes())
        .collect();
    let (mut runs, mut dwords) = (0, 0);
    for format in 0..128u32 {
        let Some(found) = BufferFormat::of(format) else {
            continue;
        };
        if found.widths[0] != 32 {
            continue;
        }
        for (extra, records) in [(0, 64), (1, 64), (2, 40), (3, 64), (6, 1)] {
            let stride = found.bytes() + extra;
            let stored = run(&mut device, v_sharp(format, stride, records), &guest);
            for thread in 0..THREADS {
                let at = (thread * stride) as usize;
                let want = match thread < records {
                    true => u32::from_le_bytes(guest[at..at + 4].try_into().expect("4 bytes")),
                    false => 0,
                };
                let got = stored[thread as usize];
                let text = format!("format {format}, stride {stride}, thread {thread}");
                assert_eq!(got, want, "{text}: {got:08x}, not {want:08x}");
                dwords += 1;
            }
            runs += 1;
        }
    }
    println!("{runs} dispatches, {dwords} dwords, 0 wrong");
    assert!(runs >= 60, "{runs}");
}
