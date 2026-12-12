#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{GuestAccess, RegistryError};

use super::Codes;

/// Equal code has one number however often it is seen; code that differs in any byte, or only
/// in length, has another.
#[test]
fn equal_code_has_one_number_and_different_code_another() {
    let mut codes = Codes::default();
    let program: Vec<u8> = (0..4096u32).map(|it| (it * 13 + 7) as u8).collect();
    let first = codes.number(&program);
    assert_eq!(codes.number(&program.clone()), first);
    let mut changed = program.clone();
    changed[4000] ^= 1;
    let other = codes.number(&changed);
    assert_ne!(other, first);
    let shorter = codes.number(&program[..4092]);
    assert!(shorter != first && shorter != other);
    assert_eq!(codes.number(&program), first, "still the first's");
    assert_eq!(codes.number(&changed), other);
}

/// Memory from 0 that counts its reads; it has no write watch, so a kept program is checked
/// by reading and comparing every byte it was made from.
struct Memory(Mutex<(Vec<u8>, u32)>);

impl Memory {
    fn reads(&self) -> u32 {
        self.0.lock().expect("memory").1
    }

    fn set(&self, at: usize, value: u8) {
        self.0.lock().expect("memory").0[at] = value;
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let mut held = self.0.lock().expect("memory");
        held.1 += 1;
        let start = address as usize;
        bytes.copy_from_slice(&held.0[start..start + bytes.len()]);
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

const AT: u64 = 0x1000;
const SAME_CODE_AT: u64 = 0x2000;
const CODE: [u32; 4] = [0x7e00_0280, 0xf800_180f, 0, 0xbf81_0000];

fn memory() -> Memory {
    let mut bytes = vec![0; 0x3000];
    for at in [AT, SAME_CODE_AT] {
        let code = program(&CODE);
        bytes[at as usize..at as usize + code.len()].copy_from_slice(&code);
    }
    Memory(Mutex::new((bytes, 0)))
}

/// FLWIN-DRAW D2: an unchanged program is the kept one with its number; one whose bytes
/// changed is loaded again and numbered by its new code.
#[test]
fn a_dispatch_program_is_kept_until_a_byte_of_it_changes() {
    let (memory, mut codes) = (memory(), Codes::default());
    let (first, number) = codes.program(AT, &memory).expect("the program");
    let (again, same) = codes.program(AT, &memory).expect("the program");
    assert!(Arc::ptr_eq(&first, &again), "kept, not loaded again");
    assert_eq!(same, number);
    assert_eq!(
        *first,
        crate::services::programs::load(AT, &memory).expect("a load")
    );
    // The same code at another address: another program, the same number.
    let (elsewhere, its) = codes.program(SAME_CODE_AT, &memory).expect("the program");
    assert!(!Arc::ptr_eq(&first, &elsewhere));
    assert_eq!(its, number, "a number is the code's");
    // A changed instruction word: loaded again, a new number.
    memory.set(AT as usize + 8, 0x01);
    let reads = memory.reads();
    let (changed, other) = codes.program(AT, &memory).expect("the program");
    assert!(memory.reads() > reads);
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_ne!(other, number);
    assert_eq!(changed.code[8], 0x01);
}
