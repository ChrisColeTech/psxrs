//! Accesses the dispatch's check can't place, on the device (`shader`'s guarded program,
//! `guarded_program.rs`): each thread loads at byte `4t ^ x` of one V# and stores at `4t ^ x ^
//! 64` of another, both V#s smaller than their bindings and some addresses outside them. The
//! module range-checks each access itself: a load outside its V# reads 0 and a store outside
//! its V# doesn't land, and neither the rest of the binding nor the memory after it changes
//! (checked against the definitions, `guarded_program::inside`). Opt-in: `PSXRS_VULKAN=1`
//! (and `PSXRS_GPU_BUS`); run with `VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation` for the
//! validation layer.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "../../shader/tests/support/dispatch.rs"]
mod dispatch;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "compute/services/mod.rs"]
mod services;

use std::sync::Arc;

// The modules above name the crate's errors as `crate::model`.
use gpu::model;

use gfx10_support::guarded_program::{self, inside};
use services::platform::{Binding, Compute, Context, Kind};
use shader::{DispatchSize, compile_dispatch};

const POISON: u8 = 0xcc;
/// What follows each binding in its memory: no access may change it.
const CANARY: u8 = 0xdd;
const AFTER: usize = 0x100;
const THREADS: u32 = 64;

fn word(index: usize) -> u32 {
    0x1000 + index as u32
}

/// One run: the final bytes of the load's memory and of the store's, with their canaries.
fn run(compute: &mut Compute, x: u32, shape: (u32, u32, u32)) -> (Vec<u8>, Vec<u8>) {
    let mut user = [0; 9];
    user[8] = x;
    let module = compile_dispatch(&guarded_program::binary(user)).unwrap_or_else(|e| panic!("{e}"));
    let buffers = module.resources().buffers.clone();
    let after = dispatch::run_shaped(
        &module,
        DispatchSize::Groups([1; 3]),
        &user,
        shape,
        |inputs| {
            let mut bindings = Vec::new();
            let mut memories = Vec::new();
            for bound in &inputs.memory {
                let found = buffers
                    .iter()
                    .find(|buffer| buffer.binding == bound.binding);
                let register = found.expect("a buffer").location.register;
                let bytes = bound.range.bytes as usize;
                let mut memory = vec![POISON; bytes];
                if register == 4 {
                    for (index, chunk) in memory.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        chunk.copy_from_slice(&word(index).to_le_bytes());
                    }
                }
                memory.extend(vec![CANARY; AFTER]);
                bindings.push(Binding {
                    binding: bound.binding,
                    kind: Kind::Storage,
                    memory: memories.len(),
                    offset: 0,
                    bytes: bound.range.bytes,
                });
                memories.push(memory);
            }
            let words: Vec<u8> = inputs.words.iter().flat_map(|w| w.to_le_bytes()).collect();
            bindings.push(Binding {
                binding: inputs.resources.words_binding.expect("a word block"),
                kind: Kind::Uniform,
                memory: memories.len(),
                offset: 0,
                bytes: words.len() as u64,
            });
            memories.push(words);
            compute.run(inputs.spirv, &bindings, &memories, inputs.groups)
        },
    );
    let after = after.expect("a checked dispatch").expect("a dispatch");
    let which = |register: u8| {
        let at = buffers.iter().position(|b| b.location.register == register);
        after[at.expect("a buffer")].clone()
    };
    (which(4), which(0))
}

fn dwords(bytes: &[u8]) -> Vec<u32> {
    let chunks = bytes.as_chunks::<4>().0;
    chunks.iter().map(|it| u32::from_le_bytes(*it)).collect()
}

#[test]
fn accesses_outside_their_v_read_zero_and_do_not_land() {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let context = Context::create_selected().expect("the PSXRS_GPU_BUS device");
    println!("PCI bus {:02x}", context.place.bus);
    let mut compute = Compute::create(Arc::new(context)).expect("a compute device");
    // The V#s: 0x400 bytes of the 0x1000 bound, as a raw buffer and as records of a stride.
    let shapes = [
        (0, 3, 0x400),
        (16, 0, 0x40),
        (8, 1, 0x20),
        (4, 2, 0x80),
        (0, 3, 0x40),
    ];
    let xs = [
        0,
        0x3c,
        0x40,
        0x100,
        0x2fc,
        0x300,
        0x3fc,
        0x400,
        0xffc,
        0x5555_5554,
        0xffff_fffc,
        6,
        0x103,
    ];
    let (mut read, mut zero, mut landed, mut dropped) = (0, 0, 0, 0);
    for shape in shapes {
        let (stride, select, records) = shape;
        let v = [0x10_0000, stride << 16, records, select << 28];
        for x in xs {
            let (loaded, stored) = run(&mut compute, x, shape);
            let (loaded, stored) = (dwords(&loaded), dwords(&stored));
            let bound = 0x1000 / 4;
            assert!(
                loaded[bound..].iter().all(|w| *w == 0xdddd_dddd),
                "L's memory after"
            );
            assert!(
                stored[bound..].iter().all(|w| *w == 0xdddd_dddd),
                "S's memory after"
            );
            let pattern: Vec<u32> = (0..bound).map(word).collect();
            assert_eq!(loaded[..bound], pattern[..], "the loaded memory changed");
            let mut wanted = vec![0xcccc_cccc_u32; bound];
            for thread in 0..THREADS {
                let at = (4 * thread) ^ x;
                let value = match inside(v, at) {
                    true => word((at >> 2) as usize),
                    false => 0,
                };
                read += usize::from(value != 0);
                zero += usize::from(value == 0);
                if inside(v, at ^ 64) {
                    wanted[((at ^ 64) >> 2) as usize] = value;
                    landed += 1;
                } else {
                    dropped += 1;
                }
            }
            assert_eq!(stored[..bound], wanted[..], "{shape:?} x {x:x}");
        }
    }
    println!("{read} loads read memory, {zero} read 0; {landed} stores landed, {dropped} dropped");
    assert!(read > 0 && zero > 0 && landed > 0 && dropped > 0);
}
