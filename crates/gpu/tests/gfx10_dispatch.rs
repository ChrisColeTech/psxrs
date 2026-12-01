//! Dispatches translated gfx10 compute programs on physical device 1 and compares every byte
//! they can write. Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "compute/services/mod.rs"]
mod services;

use constants::PHYSICAL_DEVICE_INDEX;
use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::{
    CompiledShader, DispatchEntry, FetchedWord, Generation, ShaderBinary, ShaderRegisters,
    ShaderStage, compile,
};

/// A group of 4 x 2 x 2 threads. Each thread stores its group's numbers and its own in the
/// dword at its place in the dispatch, x + 16 y + 128 z.
const GROUP: [u32; 3] = [4, 2, 2];
const PLACES: [u32; 23] = [
    0xd746_0003, // v_lshl_add_u32 v3, s4, 2, v0
    0x0401_0404,
    0xd746_0004, // v_lshl_add_u32 v4, s5, 1, v1
    0x0405_0205,
    0xd746_0005, // v_lshl_add_u32 v5, s6, 1, v2
    0x0409_0206,
    0xd746_0006, // v_lshl_add_u32 v6, v4, 4, v3
    0x040d_0904,
    0xd746_0006, // v_lshl_add_u32 v6, v5, 7, v6
    0x0419_0f05,
    0x3410_0c82, // v_lshlrev_b32 v8, 2, v6
    0xd76f_0009, // v_lshl_or_b32 v9, s4, 24, v0
    0x0401_3004,
    0xd76f_0009, // v_lshl_or_b32 v9, s5, 16, v9
    0x0425_2005,
    0xd76f_0009, // v_lshl_or_b32 v9, s6, 12, v9
    0x0425_1806,
    0xd76f_0009, // v_lshl_or_b32 v9, v1, 8, v9
    0x0425_1101,
    0xd76f_0009, // v_lshl_or_b32 v9, v2, 4, v9
    0x0425_0902,
    0xe070_1000, // buffer_store_dword v9, v8, s[0:3], 0 offen
    0x8000_0908,
];
const S_ENDPGM: u32 = 0xbf81_0000;
/// Four user words, all three group numbers and all three thread numbers.
const RESOURCES: u32 = 0x1388;
/// The places in every direction, which is four groups in each.
const PLACE_COUNT: [u32; 3] = [16, 8, 8];
/// What a place that no thread stores to keeps.
const POISON: u32 = 0xcccc_cccc;

fn enabled() -> bool {
    let enabled = std::env::var("PSXRS_VULKAN").as_deref() == Ok("1");
    if !enabled {
        println!("skipped: set PSXRS_VULKAN=1");
    }
    enabled
}

fn device() -> Compute {
    let context = Context::create(PHYSICAL_DEVICE_INDEX).expect("physical device 1");
    let name = context.device_name().expect("a device name");
    let driver = context.properties.driver_version;
    println!("physical device {PHYSICAL_DEVICE_INDEX}, {name}, driver {driver}");
    Compute::create(context).expect("a compute device")
}

fn places(ends_inside_group: bool) -> CompiledShader {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = GROUP;
    registers.dispatch = Some(DispatchEntry {
        ends_inside_group,
        ..DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("an entry state")
    });
    let words = PLACES.iter().chain(&[S_ENDPGM]);
    let code = words.flat_map(|word| word.to_le_bytes()).collect();
    let program = compile(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code,
        registers,
    });
    program.unwrap_or_else(|error| panic!("{error}"))
}

/// Dispatches `groups`, with the size in threads when the module compares it, and returns the
/// places, x first.
fn run(device: &mut Compute, limits: Option<[u32; 3]>, groups: [u32; 3]) -> Vec<u32> {
    let program = places(limits.is_some());
    let plan = &program.resources;
    let [buffer] = plan.buffers.as_slice() else {
        panic!("{:?}", plan.buffers);
    };
    let count: u32 = PLACE_COUNT.iter().product();
    let mut memories = vec![vec![POISON as u8; 4 * count as usize]];
    let mut bindings = vec![Binding {
        binding: buffer.binding,
        kind: Kind::Storage,
        memory: 0,
        offset: 0,
        bytes: 4 * u64::from(count),
    }];
    assert_eq!(plan.thread_limits.is_some(), limits.is_some());
    if let (Some(limits), Some(first)) = (limits, plan.thread_limits) {
        // The word block, as docs/waves/RDNA.md says a dispatch fills it.
        let mut block = vec![0; plan.words.len() + plan.fetched.len() * FetchedWord::COUNT + 3];
        block[first as usize..][..3].copy_from_slice(&limits);
        let bytes: Vec<u8> = block.iter().flat_map(|word| word.to_le_bytes()).collect();
        bindings.push(Binding {
            binding: plan.words_binding.expect("a word block"),
            kind: Kind::Uniform,
            memory: 1,
            offset: 0,
            bytes: bytes.len() as u64,
        });
        memories.push(bytes);
    }
    let after = device.run(&program.spirv, &bindings, &memories, groups);
    let after = after.expect("a dispatch");
    let dwords = after[0].as_chunks::<4>().0.iter();
    dwords.map(|bytes| u32::from_le_bytes(*bytes)).collect()
}

/// What every place holds after a dispatch whose threads end at `size`.
fn expected(size: [u32; 3]) -> Vec<u32> {
    let [width, height, depth] = PLACE_COUNT;
    let mut places = Vec::new();
    for z in 0..depth {
        for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
            let place = [x, y, z];
            let runs = (0..3).all(|axis| place[axis] < size[axis]);
            let [gx, gy, gz] = [0, 1, 2].map(|axis| place[axis] / GROUP[axis]);
            let [tx, ty, tz] = [0, 1, 2].map(|axis| place[axis] % GROUP[axis]);
            places.push(match runs {
                true => gx << 24 | gy << 16 | gz << 12 | ty << 8 | tz << 4 | tx,
                false => POISON,
            });
        }
    }
    places
}

fn check(name: &str, size: [u32; 3], found: &[u32]) {
    let expected = expected(size);
    assert_eq!(found.len(), expected.len());
    let wrong: Vec<_> = (0..expected.len())
        .filter(|index| found[*index] != expected[*index])
        .collect();
    let ran = expected.iter().filter(|word| **word != POISON).count();
    println!(
        "{name} {size:?}: {ran} threads of {}, {} places wrong",
        expected.len(),
        wrong.len()
    );
    if let Some(first) = wrong.first() {
        let (found, expected) = (found[*first], expected[*first]);
        panic!("{name} {size:?}: place {first} holds {found:08x}, not {expected:08x}");
    }
}

#[test]
fn whole_groups_get_their_group_and_thread_numbers() {
    if !enabled() {
        return;
    }
    let mut device = device();
    for groups in [[4, 4, 4], [1, 1, 1], [4, 1, 1], [1, 3, 1], [2, 1, 4]] {
        let size = [0, 1, 2].map(|axis| groups[axis] * GROUP[axis]);
        let found = run(&mut device, None, groups);
        check("whole groups", size, &found);
    }
}

/// The group count is rounded up, and no thread past the size runs. The sizes differ on every
/// axis and end inside a group on none, one, two or all of them.
#[test]
fn a_dispatch_sized_in_threads_runs_exactly_those_threads() {
    if !enabled() {
        return;
    }
    let mut device = device();
    let sizes: [[u32; 3]; 11] = [
        [16, 8, 4],
        [12, 6, 8],
        [13, 6, 4],
        [12, 5, 4],
        [12, 6, 3],
        [15, 7, 4],
        [9, 4, 7],
        [8, 3, 5],
        [11, 5, 3],
        [1, 1, 1],
        [3, 1, 1],
    ];
    for size in sizes {
        let groups = [0, 1, 2].map(|axis: usize| size[axis].div_ceil(GROUP[axis]));
        let found = run(&mut device, Some(size), groups);
        check("sized in threads", size, &found);
    }
}
