//! Global loads through a pointer in VGPRs on the device (docs/waves/RDNA.md batch 12):
//! `shader`'s guest program (`guest_program.rs`) reads two adjacent sections across their seam
//! through the guest map, imported a piece at a time over as many runs as it takes, and every
//! stored dword is checked against the sections' words. A read of memory no view holds, one
//! that meets the dispatch's stores, and one of a dropped view are refused by name. Opt-in:
//! `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`).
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

use gfx10_support::guest_program::{self, GROUP, STORED, STRIDE};
use gpu::model;
use rounds::guest_rounds::Guest;
use services::platform::{Binding, Compute, Context, GuestImports, Kind, OwnedSections};
use shader::{DispatchSize, MemoryRange, compile_dispatch};

const MIB: u64 = 1 << 20;
/// The first section's guest address: 4 GiB, so the pointers' high words are 1.
const FIRST: u64 = 1 << 32;
const POISON: u8 = 0xcc;

/// The word the sections hold at guest `address`.
fn guest_word(address: u64) -> u32 {
    (address as u32 >> 2) ^ 0x5a00_0000
}

fn section(address: u64) -> Vec<u32> {
    (0..MIB / 4)
        .map(|index| guest_word(address + 4 * index))
        .collect()
}

struct Device {
    compute: Compute,
    imports: GuestImports,
}

/// Runs the program with its pointers from `base`; the stored dwords, or the refusal.
fn run(
    device: &mut Device,
    sections: &OwnedSections,
    base: u64,
    stored: Vec<MemoryRange>,
) -> Result<Vec<u32>, String> {
    let user = [0, 0, 0, 0, base as u32, (base >> 32) as u32];
    let module = compile_dispatch(&guest_program::binary(user)).unwrap_or_else(|e| panic!("{e}"));
    let map = module.resources().guest_map.expect("a guest map");
    let after = dispatch::run(&module, DispatchSize::Groups([1; 3]), &user, |inputs| {
        let [buffer] = inputs.memory.as_slice() else {
            panic!("{:?}", inputs.memory);
        };
        let words: Vec<u8> = inputs
            .words
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let words_binding = inputs.resources.words_binding.expect("a word block");
        let bindings = [
            Binding {
                binding: buffer.binding,
                kind: Kind::Storage,
                memory: 0,
                offset: 0,
                bytes: buffer.range.bytes,
            },
            Binding {
                binding: words_binding,
                kind: Kind::Uniform,
                memory: 1,
                offset: 0,
                bytes: words.len() as u64,
            },
        ];
        let memories = [vec![POISON; buffer.range.bytes as usize], words];
        let Device { compute, imports } = &mut *device;
        let mut execute = |bindings: &[Binding], memories: &[Vec<u8>]| {
            compute.run(inputs.spirv, bindings, memories, inputs.groups)
        };
        let mut guest = Guest {
            imports,
            sections,
            binding: map,
            stored: stored.clone(),
            check: &|_, _| Ok(()),
        };
        guest.run(&mut execute, &bindings, &memories)
    });
    let after = after
        .expect("a checked dispatch")
        .map_err(|error| error.to_string())?;
    Ok(after[0]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .collect())
}

#[test]
fn pointers_read_guest_memory_through_its_sections() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("the PSXRS_GPU_BUS device"));
    println!(
        "PCI bus {:02x}, {}",
        context.place.bus,
        context.device_name().expect("a name")
    );
    let imports = GuestImports::create(context.clone()).expect("guest addresses on this device");
    let mut device = Device {
        compute: Compute::create(context).expect("a compute device"),
        imports,
    };
    let sections = OwnedSections::default();
    sections.add(FIRST, &section(FIRST)).expect("a section");
    sections
        .add(FIRST + MIB, &section(FIRST + MIB))
        .expect("a second section");
    // Lane 0 reads 520 bytes before the seam; lane 63 well past it.
    let base = FIRST + MIB - 0x200;
    for pass in 0..3 {
        let found = run(&mut device, &sections, base, Vec::new()).expect("a run");
        let mut wrong = 0;
        for lane in 0..u64::from(GROUP) {
            for (index, offset) in guest_program::reads(lane).iter().enumerate() {
                let expected = guest_word(base.wrapping_add_signed(*offset));
                let at = lane as usize * STRIDE + index;
                if found[at] != expected {
                    wrong += 1;
                    if wrong <= 8 {
                        println!(
                            "  lane {lane} dword {index}: {:08x}, not {expected:08x}",
                            found[at]
                        );
                    }
                }
            }
        }
        let dwords = GROUP as usize * STORED.len();
        let stored = |at: &usize| at / STRIDE < GROUP as usize && at % STRIDE < STORED.len();
        let others = (0..found.len()).filter(|at| !stored(at));
        let past = others.filter(|at| found[*at] != 0xcccc_cccc).count();
        println!("pass {pass}: {dwords} dwords, {wrong} wrong, {past} others written");
        assert_eq!((wrong, past), (0, 0));
    }
    let mut refused =
        |base, stored| run(&mut device, &sections, base, stored).expect_err("refused");
    // Past both sections, in their GiB: wanted, and no view holds it.
    let error = refused(FIRST + 4 * MIB, Vec::new());
    assert!(error.contains("which no view holds"), "{error}");
    println!("past the sections: {error}");
    // In a GiB no view touches.
    let error = refused(FIRST + (8 << 30), Vec::new());
    assert!(error.contains("no view holds"), "{error}");
    println!("another GiB: {error}");
    // A store over memory the pointers read.
    let stored = vec![MemoryRange {
        address: FIRST + MIB + 0x100,
        bytes: 4,
    }];
    let error = refused(base, stored);
    assert!(error.contains("which it also stores to"), "{error}");
    println!("a store over the reads: {error}");
    // The guest drops the second section: its import goes, and a read there is refused.
    sections.remove(FIRST + MIB);
    let error = refused(base, Vec::new());
    assert!(error.contains("no view holds"), "{error}");
    println!("a dropped section: {error}");
}
