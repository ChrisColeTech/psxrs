//! `buffer_store_format_*` through a V# in a table the user data points to (GTA VI's
//! `shaders.rpf@8c0e2d3`), run on the `PSXRS_GPU_BUS` device: the module is compiled for words
//! of 0, then for the words it finds in the table (as `dispatch/program.rs` does), checked with
//! the table's V#, and run. Every byte of the V#'s 64 records is compared with the elements
//! written out from the conversions' definitions (`shader/tests/gfx10_support/
//! store_reference.rs`). Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "compute/services/mod.rs"]
mod services;
#[path = "../../shader/tests/gfx10_support/store_reference.rs"]
mod store_reference;

use gpu::model;
use services::platform::{Binding, Compute, Context, Kind};
use shader::gfx10::{BufferFormat, NumberFormat};
use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, Generation,
    MemoryRange, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};
use store_reference::{cases, expected};

/// s_load_dwordx4 s[8:11], s[0:1], 0; v_lshl_add_u32 v4, s6, 6, v0; v_mov_b32 v0..v3, s2..s5;
/// s_waitcnt lgkmcnt(0); buffer_store_format_xyzw v[0:3], v4, s[8:11], 0 idxen; s_endpgm.
const FILL: [u32; 13] = [
    0xf408_0200,
    0xfa00_0000,
    0xd746_0004,
    0x0401_0c06,
    0x7e00_0202,
    0x7e02_0203,
    0x7e04_0204,
    0x7e06_0205,
    0xbf8c_c07f,
    0xe01c_2000,
    0x8002_0004,
    0xbf81_0000,
    0xbf9f_0000,
];
/// Six user words and group x.
const RESOURCES: u32 = 6 << 1 | 1 << 7;
const TABLE: u32 = 0x2000;
const ADDRESS: u32 = 0x1000;
/// 64 records of 16 bytes.
const HIGH: u32 = 16 << 16;
const RECORDS: u32 = 64;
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

fn user(data: [u32; 4]) -> Vec<u32> {
    vec![TABLE, 0, data[0], data[1], data[2], data[3]]
}

fn binary(formats: &[(usize, [u32; 2])]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user([0; 4]));
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    registers.store_formats = formats.to_vec();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: FILL.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The table's memory: the V# at `TABLE`, its fourth word `control`.
fn table(control: u32) -> impl FnMut(u64) -> Option<u32> {
    move |address| match address.checked_sub(u64::from(TABLE)) {
        Some(0) => Some(ADDRESS),
        Some(4) => Some(HIGH),
        Some(8) => Some(RECORDS),
        Some(12) => Some(control),
        _ => None,
    }
}

/// Compiled for words of 0, then for the words found in the table.
fn module_for(control: u32) -> DispatchModule {
    let first = compile_dispatch(&binary(&[])).expect("compiles");
    let formats = first.store_formats(&user([0; 4]), &mut table(control));
    let formats = formats.expect("the table's words");
    if first.compiled_for(&formats) {
        return first;
    }
    let module = compile_dispatch(&binary(&formats)).expect("compiles for the format");
    assert!(module.compiled_for(&formats));
    module
}

/// The V#'s records after one group stores `data` through it.
fn run(device: &mut Compute, module: &DispatchModule, control: u32, data: [u32; 4]) -> Vec<u8> {
    let [buffer] = module.resources().buffers.as_slice() else {
        panic!("{:?}", module.resources().buffers);
    };
    let range = MemoryRange {
        address: ADDRESS.into(),
        bytes: u64::from(RECORDS * 16),
    };
    let bindings = [BoundMemory {
        binding: buffer.binding,
        range,
    }];
    let others = dispatch::nothing_else();
    let user = user(data);
    let memory = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let approved = module.check(&memory, &mut table(control)).expect("checked");
    let after = approved.run(|inputs| {
        let [stored] = inputs.memory.as_slice() else {
            panic!("{:?}", inputs.memory);
        };
        let bytes = stored.range.bytes;
        let mut memories = vec![vec![POISON; bytes as usize]];
        let mut bindings = vec![Binding {
            binding: stored.binding,
            kind: Kind::Storage,
            memory: 0,
            offset: 0,
            bytes,
        }];
        if let Some(binding) = inputs.resources.words_binding {
            let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
            bindings.push(Binding {
                binding,
                kind: Kind::Uniform,
                memory: 1,
                offset: 0,
                bytes: words.len() as u64,
            });
            memories.push(words);
        }
        device.run(inputs.spirv, &bindings, &memories, inputs.groups)
    });
    let mut after = after.expect("a dispatch");
    after.swap_remove(0)
}

/// Every record holds the element, then what it held before.
fn records(element: &[u32]) -> Vec<u8> {
    let mut record: Vec<u8> = element.iter().flat_map(|word| word.to_le_bytes()).collect();
    record.resize(16, POISON);
    record.repeat(RECORDS as usize)
}

#[test]
fn every_format_of_whole_dwords_stores_through_a_table_v_sharp() {
    if !enabled() {
        return;
    }
    let mut device = device();
    let (mut runs, mut bytes) = (0, 0);
    for number in 0..128u32 {
        let format = BufferFormat::of(number);
        let scaled = format
            .is_some_and(|it| matches!(it.number, NumberFormat::Uscaled | NumberFormat::Sscaled));
        if number != 0 && !format.is_some_and(|it| it.bytes().is_multiple_of(4) && !scaled) {
            continue;
        }
        let control = number << 12 | 0xfac;
        let module = module_for(control);
        for data in cases() {
            let element = match format {
                Some(format) => expected(format, 4, data),
                None => data.to_vec(),
            };
            let found = run(&mut device, &module, control, data);
            let want = records(&element);
            if let Some(at) = (0..want.len()).find(|at| found[*at] != want[*at]) {
                let text = format!("format {number}, {data:08x?}: byte {at}");
                panic!("{text} holds {:02x}, not {:02x}", found[at], want[at]);
            }
            runs += 1;
            bytes += want.len();
        }
    }
    println!("{runs} dispatches, {bytes} bytes, 0 wrong");
    assert!(runs > 1000, "{runs}");
}
