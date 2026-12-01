#![allow(clippy::expect_used)]

//! `sceAgcCreateShader` (in `os`) against the reader of the same objects (in `shader`), which
//! was checked on every program of a title: both are given the same objects, and what the call
//! relocates must be what the reader finds. `os` cannot depend on `shader`.

#[path = "../../shader/tests/agc_support/mod.rs"]
#[allow(dead_code)]
mod objects;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
use shader::{AgcRegister, read_agc_elf};

const OBJECT: usize = 0x100;
const CREATED: usize = 0x10;
const CODE: u64 = 0x12_3456_7800;
/// The objects' shader register table, and the two entries the tests turn into the program
/// address registers.
const TABLE: usize = 0x68;

struct Guest(Arc<Mutex<Vec<u8>>>, [u64; 3]);

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let (memory, start) = (self.0.lock().expect("memory"), address as usize);
        let source = memory.get(start..start + bytes.len());
        bytes.copy_from_slice(source.ok_or_else(|| RegistryError::new("test", "read", ""))?);
        Ok(())
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let (mut memory, start) = (self.0.lock().expect("memory"), address as usize);
        let target = memory.get_mut(start..start + bytes.len());
        target
            .ok_or_else(|| RegistryError::new("test", "write", ""))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

/// A call of `sceAgcCreateShader` on `object`, and guest memory after it.
fn create(object: &[u8], code: u64) -> (Result<u64, RegistryError>, Vec<u8>) {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x1_0000_0000).expect("registry");
    let mut bytes = vec![0; 0x400];
    objects::put(&mut bytes, OBJECT, object);
    let memory = Arc::new(Mutex::new(bytes));
    let args = Guest(Arc::clone(&memory), [CREATED as u64, OBJECT as u64, code]);
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libSceAgc",
        nid: "f3dg2CSgRKY",
        caller: 0x4000,
        args: &args,
    };
    let result = registry.call(call).map(|value| match value {
        Value::Integer(value) => value,
        Value::Float(_) => unreachable!("integer result"),
    });
    let bytes = memory.lock().expect("memory").clone();
    (result, bytes)
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn wide(bytes: &[u8], at: usize) -> u64 {
    u64::from(word(bytes, at)) | u64::from(word(bytes, at + 4)) << 32
}

/// R1's object of a stage, with the program address registers in front of its checksum: the
/// entries become (low, 2), (high, 0xab00) and (checksum, hash).
fn object(stage: u8, low: u32) -> Vec<u8> {
    let mut object = objects::object(stage, false, objects::HASH);
    for (index, value) in [low, 2, low + 1, 0xab00].iter().enumerate() {
        objects::put(&mut object, TABLE + index * 4, &value.to_le_bytes());
    }
    object
}

#[test]
fn both_layouts_find_the_same_fields() {
    for (stage, low) in [(0, 0x20c), (1, 0x008), (2, 0x0c8)] {
        let plain = objects::object(stage, false, objects::HASH);
        let file = objects::elf(&objects::text(objects::CODE, objects::HASH), &plain);
        let program = read_agc_elf("test", &file).expect("R1 reads it");
        let (result, bytes) = create(&object(stage, low), CODE);
        assert_eq!(result, Ok(0), "stage {stage}");
        assert_eq!(wide(&bytes, CREATED), OBJECT as u64);
        assert_eq!(wide(&bytes, OBJECT + 0x10), CODE);
        // Each pointer the call made absolute reaches what the reader found through it.
        let at = |field: usize| wide(&bytes, OBJECT + field) as usize;
        let register = |address: usize| AgcRegister {
            index: word(&bytes, address),
            value: word(&bytes, address + 4),
        };
        let shader = &program.shader;
        assert_eq!(register(at(0x18)), shader.context[0]);
        assert_eq!(register(at(0x20) + 16), shader.shader[2]);
        assert_eq!(register(at(0x28)), shader.specials.geometry_control);
        assert_eq!(word(&bytes, at(0x30)), shader.inputs[0].0);
        assert_eq!(word(&bytes, at(0x38)), shader.outputs[0].0);
        assert_eq!(wide(&bytes, OBJECT + 0x08), 0, "no user data");
        // The call found the stage and the count the reader found: the program's address is in
        // this stage's registers. Its offset was 2 units of 256 bytes.
        assert_eq!(shader.shader.len(), 3);
        let address = CODE + 0x200;
        let expected = [low, (address >> 8) as u32, low + 1];
        let table = at(0x20);
        assert_eq!(
            [0, 4, 8].map(|offset| word(&bytes, table + offset)),
            expected
        );
        let high = 0xab00 | (address >> 40) as u32;
        assert_eq!(word(&bytes, table + 12), high, "its other bits are kept");
    }
}

#[test]
fn user_data_pointers_are_relocated() {
    let mut bytes = object(1, 0x008);
    let table = bytes.len();
    objects::put(&mut bytes, 0x08, &((table - 8) as u64).to_le_bytes());
    for (index, relative) in [0x40u64, 0, 0x20, 0, 8].iter().enumerate() {
        bytes.extend_from_slice(&relative.to_le_bytes());
        assert_eq!(bytes.len(), table + index * 8 + 8);
    }
    let (result, memory) = create(&bytes, CODE);
    assert_eq!(result, Ok(0));
    let start = OBJECT + table;
    assert_eq!(wide(&memory, OBJECT + 8), start as u64);
    let found = [0, 1, 2, 3, 4].map(|index| wide(&memory, start + index * 8));
    let at = |offset: usize| (start + offset) as u64;
    assert_eq!(found, [at(0x40), 0, at(0x30), 0, at(0x28)]);
}

#[test]
fn a_refused_object_is_left_alone() {
    let unchanged = |object: &[u8], code: u64| {
        let (result, bytes) = create(object, code);
        assert_eq!(&bytes[OBJECT..OBJECT + object.len()], object);
        assert_eq!(wide(&bytes, CREATED), 0);
        result
    };
    let good = object(0, 0x20c);
    let with = |at: usize, value: u8| {
        let mut changed = good.clone();
        changed[at] = value;
        changed
    };
    assert_eq!(unchanged(&good, 0), Ok(0x8002_0016));
    assert_eq!(unchanged(&with(0, 0), CODE), Ok(0x8a6c_0003));
    assert_eq!(unchanged(&with(4, 0x17), CODE), Ok(0x8a6c_0004));
    assert_eq!(unchanged(&with(0x10, 1), CODE), Ok(0x8a6c_001f));
    for (object, code, named) in [
        (with(0x5a, 9), CODE, "shader stage 9"),
        (good.clone(), CODE + 0x80, "code at"),
        (good.clone(), 1 << 48, "code at"),
    ] {
        let error = unchanged(&object, code).expect_err("stops by name");
        assert!(error.detail.contains(named), "{error}");
    }
}

#[test]
fn a_program_needs_its_address_registers() {
    // R1's object has none, and here the high one does not follow the low one.
    let plain = objects::object(2, false, objects::HASH);
    assert_eq!(create(&plain, CODE).0, Ok(0x8a6c_0005));
    let mut apart = object(2, 0x0c8);
    objects::put(&mut apart, TABLE + 8, &[0xca]);
    assert_eq!(create(&apart, CODE).0, Ok(0x8a6c_0005));
    // A front half has no program address.
    let mut front = plain;
    front[0x5a] = 4;
    let (result, bytes) = create(&front, CODE);
    assert_eq!(result, Ok(0));
    assert_eq!(word(&bytes, OBJECT + TABLE + 4), 7, "unchanged");
}
