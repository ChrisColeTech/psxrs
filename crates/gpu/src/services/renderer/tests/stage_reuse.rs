#![allow(clippy::expect_used)]

//! A draw stage reused when its inputs are the last draw's (FLWIN-DRAW D3): equal inputs give
//! what a fresh load gives; any differing register word, user-data word, program byte or byte
//! the load read is a load.

use std::sync::{Arc, Mutex};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ShaderStage;

use super::{Inputs, load};
use crate::constants::registers::*;
use crate::model::Registers;
use crate::services::renderer::modules::Modules;

const VERTEX: u64 = 0x1000;
const PIXEL: u64 = 0x2000;

/// Memory from 0 whose watch keeps the contract (a look since a stamp is unchanged exactly when
/// nothing was written after it), counting reads.
#[derive(Default)]
struct Memory {
    bytes: Mutex<Vec<u8>>,
    /// Each read's address.
    reads: Mutex<Vec<u64>>,
    clock: Mutex<(u64, u64)>,
}

impl Memory {
    /// How many reads at `at` there have been.
    fn reads_at(&self, at: u64) -> usize {
        let reads = self.reads.lock().expect("reads");
        reads.iter().filter(|read| **read == at).count()
    }

    fn wrote(&self, at: u64, value: u8) {
        self.bytes.lock().expect("bytes")[at as usize] = value;
        let mut clock = self.clock.lock().expect("clock");
        clock.0 += 1;
        clock.1 = clock.0;
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads.lock().expect("reads").push(address);
        let held = self.bytes.lock().expect("bytes");
        let start = address as usize;
        bytes.copy_from_slice(&held[start..start + bytes.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("loading writes nothing")
    }

    fn watch(&self, _: u64, _: u64, since: Option<Stamp>) -> Watched {
        let mut clock = self.clock.lock().expect("clock");
        clock.0 += 1;
        let stamp = Stamp {
            epoch: clock.0,
            layout: 0,
        };
        Watched {
            stamp: Some(stamp),
            unchanged: since.is_some_and(|since| since.epoch >= clock.1),
        }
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

/// v_mov_b32 v0, 0, then exp pos0 done (vertex) or exp mrt0 done vm (pixel), and s_endpgm.
fn memory() -> Memory {
    let mut bytes = vec![0; 0x3000];
    for (address, export) in [(VERTEX, 0xf800_08cf), (PIXEL, 0xf800_180f)] {
        let code = program(&[0x7e00_0280, export, 0, 0xbf81_0000]);
        bytes[address as usize..address as usize + code.len()].copy_from_slice(&code);
    }
    let memory = Memory::default();
    *memory.bytes.lock().expect("bytes") = bytes;
    memory
}

/// Both programs, each with two user-data words.
fn registers() -> Registers {
    let mut registers = Registers::new().expect("registers");
    for (base, address) in [(VERTEX_PROGRAM, VERTEX), (PIXEL_PROGRAM, PIXEL)] {
        let words = [(address >> 8) as u32, 0, 0, 2 << 1, 0x11, 0x22];
        registers.write(base, &words).expect("a program");
    }
    registers
}

#[test]
fn equal_inputs_give_what_a_fresh_load_gives() {
    let (memory, drawn) = (memory(), registers());
    let mut modules = Modules::new(true);
    let first = load(&drawn, &mut modules, &memory).expect("loaded");
    let again = load(&drawn, &mut modules, &memory).expect("reused");
    let fresh = load(&drawn, &mut Modules::new(true), &memory).expect("fresh");
    for ((one, two), three) in first.iter().zip(&again).zip(&fresh) {
        assert!(Arc::ptr_eq(&one.0.module, &two.0.module), "the kept module");
        assert_eq!(*two.1, *three.1, "the linked words a fresh load makes");
        assert_eq!(
            (two.0.hash, &two.0.user_data),
            (three.0.hash, &three.0.user_data)
        );
    }
    // User data these programs never read: the kept stage, with the draw's own user data.
    let mut other = registers();
    other.write(PIXEL_PROGRAM + 5, &[0x33]).expect("user data");
    let [_, (pixel, words)] = load(&other, &mut modules, &memory).expect("reused");
    assert!(Arc::ptr_eq(&pixel.module, &first[1].0.module));
    assert_eq!(pixel.user_data, [0x11, 0x33]);
    assert_eq!(*words, *first[1].1);
}

/// Draws that take turns between two pixel programs each find their own last load: the
/// held words (marked here) come back for the program they were kept for.
#[test]
fn programs_taking_turns_each_keep_their_load() {
    const OTHER: u64 = 0x2400;
    let memory = memory();
    {
        let mut bytes = memory.bytes.lock().expect("bytes");
        let code = bytes[PIXEL as usize..][..0x100].to_vec();
        bytes[OTHER as usize..][..0x100].copy_from_slice(&code);
    }
    let mut other = registers();
    other
        .write(PIXEL_PROGRAM, &[(OTHER >> 8) as u32])
        .expect("a program");
    let mut modules = Modules::new(true);
    load(&registers(), &mut modules, &memory).expect("loaded");
    load(&other, &mut modules, &memory).expect("loaded");
    assert_eq!(modules.last_stages[1].len(), 2);
    let marked: crate::services::kept::Shared<u32> = vec![7u32].into();
    let held = modules.last_stages[1].get_mut(&PIXEL).expect("kept");
    held.words = marked.clone();
    let [_, (_, words)] = load(&registers(), &mut modules, &memory).expect("reused");
    assert_eq!(*words, *marked, "the first program's kept load");
    let [_, (_, words)] = load(&other, &mut modules, &memory).expect("reused");
    assert_ne!(*words, *marked);
}

/// Each register class a stage reads, and its user data and program: any word that differs
/// makes other inputs. A vertex stage doesn't read the pixel stage's registers.
#[test]
fn any_differing_word_is_other_inputs() {
    let pixel = (PIXEL_PROGRAM, ShaderStage::Pixel);
    let vertex = (VERTEX_PROGRAM, ShaderStage::Vertex);
    let base = registers();
    let changed = [
        PIXEL_PROGRAM,
        PIXEL_PROGRAM + 5,
        PIXEL_INPUT_ENABLE,
        INSTANCE_STEP_RATE_0 + 1,
        PRIMITIVE_TYPE,
        COLOR_TARGET_MASK,
        BLEND_CONTROL_0,
        COLOR_EXPORT_FORMAT,
        DEPTH_SHADER_CONTROL,
        PIXEL_INPUT_CONTROL_0 + 31,
    ];
    for register in changed {
        let mut other = registers();
        let word = other.get(register) ^ 0x40;
        other.write(register, &[word]).expect("a register");
        assert_ne!(
            Inputs::of(&base, pixel),
            Inputs::of(&other, pixel),
            "{register:#x}"
        );
        let vertex_reads = [PIXEL_INPUT_ENABLE, INSTANCE_STEP_RATE_0 + 1];
        let reads = vertex_reads.contains(&register);
        let same = Inputs::of(&base, vertex) == Inputs::of(&other, vertex);
        assert_eq!(same, !reads, "{register:#x}");
    }
    let mut other = registers();
    other.write(VERTEX_PROGRAM + 4, &[0x12]).expect("user data");
    assert_ne!(Inputs::of(&base, vertex), Inputs::of(&other, vertex));
}

#[path = "stage_reuse_kept.rs"]
mod kept;
