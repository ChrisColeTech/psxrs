//! Loads through a V# a dispatch loads while it runs, on the device (docs/waves/RDNA.md, the
//! bindless tables): `shader`'s loaded program (`loaded_program.rs`) takes each wave's V#
//! from a bound table and reads guest memory through it by the guest map, over every range
//! check, a carry into the high address word and four scalar offsets; every stored dword is
//! checked against the definitions (`loaded_program::expected`). A V# shape with no rule is
//! refused by name. Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

/// The dispatch runner's rounds, with its refusal.
mod rounds {
    pub mod program {
        pub fn refused(reason: &str) -> gpu::model::Error {
            gpu::model::Error::Unsupported(format!("a gfx10 dispatch's program {reason}"))
        }
    }
    #[path = "../../src/services/gfx10/dispatch/guest_rounds.rs"]
    pub mod guest_rounds;
}

use std::sync::Arc;

// The modules above name the crate's errors as `crate::model`.
use gpu::model;

use gfx10_support::loaded_program::{self, GROUP, STORED, STRIDE, WAVE, WAVE_ENTRY, expected};
use rounds::guest_rounds::Guest;
use services::platform::{Binding, Compute, Context, GuestImports, Kind, OwnedSections};
use shader::{DispatchSize, compile_dispatch};

const MIB: u64 = 1 << 20;
const POISON: u8 = 0xcc;
/// Two sections at 4 GiB, and two across the seam at 12 GiB.
const SECTIONS: [u64; 4] = [1 << 32, (1 << 32) + MIB, (3 << 32) - MIB, 3 << 32];

fn guest_word(address: u64) -> u32 {
    ((address >> 2) as u32 ^ (address >> 32) as u32).wrapping_mul(0x9e37_79b9) | 1
}

fn descriptor(base: u64, stride: u32, records: u32, select: u32, more: u32) -> [u32; 4] {
    let high = (base >> 32) as u32 & 0xffff | stride << 16;
    [base as u32, high, records, select << 28 | more]
}

struct Device {
    compute: Compute,
    imports: GuestImports,
}

/// Runs the program with `table` bound; the stored dwords, or the refusal.
fn run(
    device: &mut Device,
    sections: &OwnedSections,
    table: &[u32],
    soffset: u32,
) -> Result<Vec<u32>, String> {
    let mut user = [0; 9];
    user[8] = soffset;
    let module = compile_dispatch(&loaded_program::binary(user)).unwrap_or_else(|e| panic!("{e}"));
    let map = module.resources().guest_map.expect("a guest map");
    let buffers = module.resources().buffers.clone();
    let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &user, |inputs| {
        let words: Vec<u8> = inputs
            .words
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let mut bindings = Vec::new();
        let mut memories = Vec::new();
        for bound in &inputs.memory {
            let resource = buffers
                .iter()
                .find(|buffer| buffer.binding == bound.binding);
            let register = resource.expect("a buffer").location.register;
            let mut bytes = vec![POISON; bound.range.bytes as usize];
            if register == 4 {
                let table: Vec<u8> = table.iter().flat_map(|word| word.to_le_bytes()).collect();
                bytes[..table.len()].copy_from_slice(&table);
            }
            bindings.push(Binding {
                binding: bound.binding,
                kind: Kind::Storage,
                memory: memories.len(),
                offset: 0,
                bytes: bound.range.bytes,
            });
            memories.push(bytes);
        }
        bindings.push(Binding {
            binding: inputs.resources.words_binding.expect("a word block"),
            kind: Kind::Uniform,
            memory: memories.len(),
            offset: 0,
            bytes: words.len() as u64,
        });
        memories.push(words);
        let Device { compute, imports } = &mut *device;
        let mut execute = |bindings: &[Binding], memories: &[Vec<u8>]| {
            compute.run(inputs.spirv, bindings, memories, inputs.groups)
        };
        let stored = inputs.memory.iter().map(|bound| bound.range).collect();
        let mut guest = Guest {
            imports,
            sections,
            binding: map,
            stored,
            check: &|_, _| Ok(()),
        };
        guest.run(&mut execute, &bindings, &memories)
    });
    let after = after
        .expect("a checked dispatch")
        .map_err(|error| error.to_string())?;
    let stores = buffers
        .iter()
        .position(|buffer| buffer.location.register == 0);
    let stores = &after[stores.expect("the stores' buffer")];
    Ok(stores
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .collect())
}

#[test]
fn loaded_descriptors_read_guest_memory() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("the PSXRS_GPU_BUS device"));
    let name = context.device_name().expect("a name");
    println!("PCI bus {:02x}, {name}", context.place.bus);
    let imports = GuestImports::create(context.clone()).expect("guest addresses on this device");
    let mut device = Device {
        compute: Compute::create(context).expect("a compute device"),
        imports,
    };
    let sections = OwnedSections::default();
    for start in SECTIONS {
        let words: Vec<u32> = (0..MIB / 4)
            .map(|index| guest_word(start + 4 * index))
            .collect();
        sections.add(start, &words).expect("a section");
    }
    let base = (1 << 32) + 0x1000;
    let pairs = [
        (descriptor(base, 0, 64, 3, 0), descriptor(base, 8, 20, 0, 0)),
        (
            descriptor(base, 12, 33, 1, 0),
            descriptor((3 << 32) - 0x40, 4, 1000, 1, 0),
        ),
        (
            descriptor(base, 0x100, 0x2000_0000, 3, 0),
            descriptor(base, 4, 0, 2, 0),
        ),
        (
            descriptor(base, 16, 100, 3, 0),
            descriptor(base, 0, 8, 3, 0),
        ),
    ];
    for (first, second) in pairs {
        let mut table = vec![0; 16];
        table[WAVE_ENTRY[0]..WAVE_ENTRY[0] + 4].copy_from_slice(&first);
        table[WAVE_ENTRY[1]..WAVE_ENTRY[1] + 4].copy_from_slice(&second);
        for soffset in [0, 4, 6, 100] {
            let found = run(&mut device, &sections, &table, soffset).expect("a run");
            let (mut dwords, mut wrong) = (0, 0);
            for thread in 0..GROUP {
                let descriptor = [first, second][(thread / WAVE) as usize];
                let (wanted, stops) = expected(descriptor, thread, soffset, &guest_word);
                assert!(!stops, "{descriptor:08x?}: a shape with no rule");
                for (index, wanted) in wanted.iter().enumerate() {
                    let at = thread as usize * STRIDE + index;
                    let wanted = wanted.expect("a ruled shape");
                    dwords += 1;
                    if found[at] != wanted {
                        wrong += 1;
                        if wrong <= 8 {
                            println!(
                                "  thread {thread} dword {index}: {:08x}, not {wanted:08x}",
                                found[at]
                            );
                        }
                    }
                }
            }
            let stored = |at: &usize| at / STRIDE < GROUP as usize && at % STRIDE < STORED.len();
            let past = (0..found.len())
                .filter(|at| !stored(at) && found[*at] != 0xcccc_cccc)
                .count();
            println!(
                "{first:08x?} {second:08x?} soffset {soffset}: {dwords} dwords, {wrong} wrong, {past} others written"
            );
            assert_eq!((wrong, past), (0, 0));
        }
    }
    // A swizzled V# with a stride: no rule here, and the run says so.
    let mut swizzled = descriptor(base, 4, 300, 3, 0);
    swizzled[1] |= 1 << 31;
    let mut table = vec![0; 16];
    table[..4].copy_from_slice(&swizzled);
    table[8..12].copy_from_slice(&swizzled);
    let error = run(&mut device, &sections, &table, 0).expect_err("refused");
    assert!(error.contains("whose shape no rule reads"), "{error}");
    println!("swizzled: {error}");
}
