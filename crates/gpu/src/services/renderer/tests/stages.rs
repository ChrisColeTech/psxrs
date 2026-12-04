#![allow(clippy::expect_used)]

//! A PS4 draw's two modules, from synthetic programs in guest memory.

use os::{GuestAccess, RegistryError};

use super::{Modules, load};
use crate::constants::registers::{PIXEL_PROGRAM, VERTEX_PROGRAM};
use crate::model::Registers;

const VERTEX: u64 = 0x1000;
const PIXEL: u64 = 0x2000;

/// Memory from 0.
struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        let found = self.0.get(start..start + bytes.len());
        let unmapped = || RegistryError::new("test", "memory", format!("{address:#x}"));
        bytes.copy_from_slice(found.ok_or_else(unmapped)?);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("loading writes nothing")
    }
}

/// The prologue, whose literal places the record, then code and the binary-info record.
fn program(code: &[u32]) -> Vec<u8> {
    let literal = code.len() as u32 / 2 + 2;
    let mut words = vec![0xbeeb_03ff, literal];
    words.extend(code);
    words.resize((literal as usize + 1) * 2, 0);
    let length = (code.len() as u32 + 2) * 4;
    let signature = [*b"OrbS", [b'h', b'd', b'r', 7]].map(u32::from_le_bytes);
    words.extend(signature);
    words.extend([length << 8 | 1 << 2, 0, 9, 0, 0]);
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A vertex program's untyped format load gets the format of the V# in its user data: the
/// module is compiled again with it, and a V# without a rule stops the draw by name.
#[test]
fn an_untyped_load_takes_the_format_of_its_v_sharp() {
    let mut memory = vec![0; 0x3000];
    // buffer_load_format_xyzw v[4:7], v0, s[8:11], 0 idxen; exp pos0 v4, v5, v6, v7 done;
    // then the pixel program of the test above.
    let vertex = [
        0xe00c_2000,
        0x8002_0400,
        0xf800_08cf,
        0x0706_0504,
        0xbf81_0000,
    ];
    let pixel = [0x7e00_0280, 0xf800_180f, 0, 0xbf81_0000];
    for (address, code) in [(VERTEX, &vertex[..]), (PIXEL, &pixel[..])] {
        let bytes = program(code);
        let start = address as usize;
        memory[start..start + bytes.len()].copy_from_slice(&bytes);
    }
    let memory = Memory(memory);
    let drawn = |word3: u32, modules: &mut Modules| {
        let mut registers = Registers::new().expect("registers");
        registers
            .write(PIXEL_PROGRAM, &[(PIXEL >> 8) as u32, 0, 0, 0])
            .expect("a program");
        // The address, then 16 user words (count in bits 1-5 of the fourth), whose s[8:11]
        // hold the V#.
        let mut words = vec![0; 4 + 16];
        words[0] = (VERTEX >> 8) as u32;
        words[3] = 16 << 1;
        words[4 + 11] = word3;
        registers.write(VERTEX_PROGRAM, &words).expect("a program");
        load(&registers, modules, &memory).map(|[(vertex, _), _]| vertex.module)
    };
    let mut modules = Modules::new(true);
    // 32_32_32_32 float, x y z w.
    let float = 4 | 5 << 3 | 6 << 6 | 7 << 9 | 7 << 12 | 14 << 15;
    let module = drawn(float, &mut modules).expect("drawn");
    assert_eq!(module.resources.untyped.len(), 1);
    // The same V# again is the same module; another format, another one.
    let again = drawn(float, &mut modules).expect("drawn");
    assert!(std::sync::Arc::ptr_eq(&module, &again));
    let uint = drawn(float & !(7 << 12) | 4 << 12, &mut modules).expect("drawn");
    assert!(!std::sync::Arc::ptr_eq(&module, &uint));
    // Each stage's first pass is kept once, by its program and user data's shape: a V# word
    // past the shape bits changes the second pass, not the recipe.
    assert_eq!(modules.recipes.len(), 2);
    let refused = drawn(1 << 30, &mut modules).err().expect("refused");
    assert!(refused.to_string().contains("not a buffer's"), "{refused}");
}

/// Both modules ask to keep NaN, infinity and -0.0 (execution mode 4461 for 32 bits) exactly
/// when the device can. The renderer used to say nothing, so no PS4 module asked for it, and
/// 25 of 150 results were wrong (docs/waves/RDNA.md, "The gfx7 check").
#[test]
fn both_modules_keep_special_floats_only_on_a_device_that_can() {
    let mut memory = vec![0; 0x3000];
    // v_mov_b32 v0, 0, then exp pos0 done or exp mrt0 done vm, and s_endpgm.
    for (address, export) in [(VERTEX, 0xf800_08cf), (PIXEL, 0xf800_180f)] {
        let bytes = program(&[0x7e00_0280, export, 0, 0xbf81_0000]);
        let start = address as usize;
        memory[start..start + bytes.len()].copy_from_slice(&bytes);
    }
    let mut registers = Registers::new().expect("registers");
    for (base, address) in [(VERTEX_PROGRAM, VERTEX), (PIXEL_PROGRAM, PIXEL)] {
        let words = [(address >> 8) as u32, 0, 0, 0];
        registers.write(base, &words).expect("a program");
    }
    let memory = Memory(memory);
    for preserves in [true, false] {
        let mut modules = Modules::new(preserves);
        for (_, spirv) in load(&registers, &mut modules, &memory).expect("two modules") {
            let mut modes = spirv.windows(4);
            let asks = modes.any(|it| it[0] == 4 << 16 | 16 && it[2..] == [4461, 32]);
            assert_eq!(asks, preserves);
        }
    }
}
