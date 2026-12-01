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
