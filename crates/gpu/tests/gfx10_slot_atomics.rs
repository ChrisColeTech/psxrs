//! Stores at a counter's slots and the atomics with no device instruction of their own, on
//! physical device `PSXRS_GPU_BUS`, through the check every dispatch needs. 64 threads take
//! numbers from a counter (`buffer_atomic_add ... glc`, s[0:3]) and store a record at the
//! number plus a word (s20) through a V# of 16-byte records (s[4:7]); the last six numbers are
//! past its 60 records, so the console drops those stores. Then, through one raw buffer
//! (s[8:11]): increment and decrement with a limit at one dword each, float minimum and
//! maximum of words each thread loads (s[12:15], one a NaN), compare-swap and swap of each
//! thread's own dword; the four `glc` results go to s[16:19], 16 bytes a thread. Opt-in:
//! `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words (`slot_atomics/words.rs`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "compute/services/mod.rs"]
mod services;
#[path = "slot_atomics/words.rs"]
mod words;

use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{
    BoundMemory, BufferResource, DispatchEntry, DispatchMemory, DispatchSize, Generation,
    MemoryRange, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};
use words::{PLUS, POISON, PROGRAM, RECORDS, STRIDE, THREADS, expected, initial};

const USER_WORDS: usize = 24;
/// Twenty-four user words and thread x.
const RESOURCES: u32 = 24 << 1;

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn words_of(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks::<4>().0;
    (chunks.iter())
        .map(|chunk| u32::from_le_bytes(*chunk))
        .collect()
}

/// The V#s' words and the added word: s[4:7] has records, the others are raw.
fn bound(buffers: &[BufferResource]) -> (Vec<u32>, Vec<BoundMemory>) {
    let mut user_data = vec![0; USER_WORDS];
    user_data[20] = PLUS;
    let mut bindings = Vec::new();
    for (index, buffer) in buffers.iter().enumerate() {
        let first = usize::from(buffer.location.register);
        let address = dispatch::address(index);
        let words = match first {
            4 => [address as u32, STRIDE << 16, RECORDS, 0],
            _ => [address as u32, 0, dispatch::BUFFER_BYTES, 3 << 28],
        };
        user_data[first..first + 4].copy_from_slice(&words);
        let bytes = dispatch::BUFFER_BYTES.into();
        let range = MemoryRange { address, bytes };
        let binding = buffer.binding;
        bindings.push(BoundMemory { binding, range });
    }
    (user_data, bindings)
}

fn sorted(words: &[u32]) -> Vec<u32> {
    let mut words = words.to_vec();
    words.sort_unstable();
    words
}

#[test]
fn slot_stores_and_exchange_loops_run_as_the_console_runs_them() {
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
    let (user_data, bindings) = bound(&buffers);
    let first = |binding: u32| {
        let found = buffers.iter().find(|it| it.binding == binding);
        found.expect("a buffer").location.register
    };
    let others = dispatch::nothing_else();
    let memory = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    let mut wrong = 0;
    for run in 0..5 {
        let approved = module.check(&memory, &mut |_| None);
        let approved = approved.unwrap_or_else(|error| panic!("{error}"));
        let (ran, registers) = approved.run(|inputs| {
            let mut memories = Vec::new();
            let mut bound = Vec::new();
            for it in &inputs.memory {
                memories.push(bytes(&initial(first(it.binding))));
                let memory = memories.len() - 1;
                let (binding, bytes, kind) = (it.binding, it.range.bytes, Kind::Storage);
                let offset = 0;
                bound.push(Binding {
                    binding,
                    kind,
                    memory,
                    offset,
                    bytes,
                });
            }
            if let Some(binding) = inputs.resources.words_binding {
                bound.push(Binding {
                    binding,
                    kind: Kind::Uniform,
                    memory: memories.len(),
                    offset: 0,
                    bytes: 4 * inputs.words.len() as u64,
                });
                memories.push(bytes(&inputs.words));
            }
            let registers: Vec<u8> = inputs.memory.iter().map(|it| first(it.binding)).collect();
            let ran = device.run(inputs.spirv, &bound, &memories, inputs.groups);
            (ran, registers)
        });
        let after = ran.expect("a dispatch");
        let at = |wanted: u8| {
            let index = registers.iter().position(|it| *it == wanted);
            words_of(&after[index.expect("a binding")])
        };
        // What each thread's increment, decrement, compare-swap and swap found.
        let found = at(16);
        let column = |at: usize| -> Vec<u32> { (0..64).map(|t| found[4 * t + at]).collect() };
        let wanted_inc = sorted(&(990..=1000).chain(0..53).collect::<Vec<u32>>());
        wrong += usize::from(sorted(&column(0)) != wanted_inc);
        let wanted_dec = sorted(&(0..=30).chain(968..=1000).collect::<Vec<u32>>());
        wrong += usize::from(sorted(&column(1)) != wanted_dec);
        for (t, (exchanged, swapped)) in column(2).into_iter().zip(column(3)).enumerate() {
            let base = if t % 2 == 0 { 0x5000 } else { 0x7000 };
            wrong += usize::from(exchanged != base + t as u32);
            wrong += usize::from(swapped != 0x9000 + t as u32);
        }
        // Each record names its thread and number; the records expected from those numbers
        // put each at its number's slot, so a record at another slot, or two threads' at one,
        // is wrong. The counter moved by one a thread.
        let mut numbers = vec![0; THREADS as usize];
        let mut stored = 0;
        for record in at(4).chunks(4).take(RECORDS as usize) {
            if record[0] != POISON {
                numbers[record[0] as usize] = record[1];
                stored += 1;
            }
        }
        for (first, name) in [(0, "counter"), (4, "records"), (8, "atomics")] {
            let expected = expected(first, &numbers);
            for (dword, (found, wanted)) in at(first).iter().zip(&expected).enumerate() {
                if found != wanted {
                    wrong += 1;
                    println!("run {run} {name} dword {dword}: {found:08x}, not {wanted:08x}");
                }
            }
        }
        println!("run {run}: {stored} records stored, {wrong} wrong so far");
        wrong += usize::from(stored != 58);
    }
    assert_eq!(wrong, 0);
}
