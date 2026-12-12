#![allow(clippy::expect_used)]

//! A draw stage reused when its inputs are the last draw's (FLWIN-DRAW D3): equal inputs give
//! what a fresh load gives; any differing register word, user-data word, program byte or byte
//! the load read is a load.

use std::sync::{Arc, Mutex};

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ShaderStage;

use super::check::kept;
use super::{Held, Inputs, load};
use crate::constants::registers::*;
use crate::model::Registers;
use crate::services::renderer::modules::{Module, Modules};

const VERTEX: u64 = 0x1000;
const PIXEL: u64 = 0x2000;
/// Where a descriptor the "load" read lives.
const TABLE: u64 = 0x2800;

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
    let (memory, registers) = (memory(), registers());
    let mut modules = Modules::new(true);
    let first = load(&registers, &mut modules, &memory).expect("loaded");
    let again = load(&registers, &mut modules, &memory).expect("reused");
    let fresh = load(&registers, &mut Modules::new(true), &memory).expect("fresh");
    for ((one, two), three) in first.iter().zip(&again).zip(&fresh) {
        assert!(Arc::ptr_eq(&one.0.module, &two.0.module), "the kept module");
        assert_eq!(*two.1, *three.1, "the linked words a fresh load makes");
        assert_eq!(
            (two.0.hash, &two.0.user_data),
            (three.0.hash, &three.0.user_data)
        );
    }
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

/// A held load for the pixel program, whose load read the 16 bytes at `TABLE`.
fn held(modules: &mut Modules, memory: &Memory) -> Held {
    let program = modules.program(PIXEL, memory).expect("the program");
    let module = Arc::new(Module::binding(Default::default()));
    let bytes = memory.bytes.lock().expect("bytes")[TABLE as usize..][..16].to_vec();
    Held {
        inputs: Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel)),
        program,
        fetch: None,
        stage: (module, 9),
        words: vec![1u32, 2].into(),
        reads: vec![(TABLE, bytes, None)],
    }
}

#[test]
fn a_read_that_changed_is_a_load_and_one_unchanged_is_not_read_again() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    // No stamp yet: read and compared, then stamped.
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 1);
    assert!(held.reads[0].2.is_some(), "stamped once found equal");
    // Unchanged since that stamp: not read again.
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 1);
    // Written (by the guest or the device), with other bytes: a load.
    memory.wrote(TABLE + 3, 0x7f);
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 2);
}

/// A write that leaves the same bytes: compared equal, still kept, and stamped again.
#[test]
fn a_write_of_the_same_bytes_compares_equal() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    let stamp = held.reads[0].2;
    memory.wrote(TABLE + 3, 0);
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_ne!(held.reads[0].2, stamp);
}

#[test]
fn another_program_or_other_inputs_is_a_load() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let mut other = registers();
    other.write(BLEND_CONTROL_0, &[1]).expect("a register");
    let inputs = Inputs::of(&other, (PIXEL_PROGRAM, ShaderStage::Pixel));
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    // A byte of the program's code changes: the kept program is not the one memory holds.
    memory.wrote(PIXEL + 8, 0x01);
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
}
