#![allow(clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use gpu::programs::{fetch_call, load, load_fetch};
use os::{GuestAccess, RegistryError};

/// Guest memory as byte runs at their addresses; unwritten bytes cannot be read.
#[derive(Default)]
struct Memory(Mutex<BTreeMap<u64, u8>>);

impl Memory {
    fn put(&self, address: u64, words: &[u32]) {
        let mut memory = self.0.lock().expect("memory");
        let bytes = words.iter().flat_map(|word| word.to_le_bytes());
        for (index, byte) in bytes.enumerate() {
            memory.insert(address + index as u64, byte);
        }
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        for (index, byte) in bytes.iter_mut().enumerate() {
            let at = address + index as u64;
            *byte = *memory
                .get(&at)
                .ok_or_else(|| RegistryError::new("test", "read", format!("{at:#x}")))?;
        }
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test", "write", "read-only"))
    }
}

const S_ENDPGM: u32 = 0xbf81_0000;
/// `s_swappc_b64 s[0:1], s[0:1]` with the pair at SGPR 4 as its source.
const CALL_THROUGH_S4: u32 = 0xbe80_2104;

/// A program: the prologue (its literal places the record), code, padding, then the
/// binary-info record with the code's length and a hash.
fn program(code: &[u32], hash: u64) -> Vec<u32> {
    let literal = code.len() as u32 / 2 + 2;
    let mut words = vec![0xbeeb_03ff, literal];
    words.extend_from_slice(code);
    words.resize((literal as usize + 1) * 2, 0);
    let code_bytes = (code.len() as u32 + 2) * 4;
    let packed = code_bytes << 8 | 1 << 2;
    let record = [
        u32::from_le_bytes(*b"OrbS"),
        u32::from_le_bytes([b'h', b'd', b'r', 7]),
        packed,
        0,
        hash as u32,
        (hash >> 32) as u32,
        0x1234_5678,
    ];
    words.extend(record);
    words
}

/// A program is read up to its record: the code is the length the record gives, the hash is
/// the record's; a vertex program's fetch call names its register pair.
#[test]
fn a_program_is_found_by_its_prologue_and_record() {
    let memory = Memory::default();
    let hash = 0x0123_4567_89ab_cdef;
    memory.put(0x2000_0000, &program(&[CALL_THROUGH_S4, S_ENDPGM], hash));
    let loaded = load(0x2000_0000, &memory).expect("load");
    assert_eq!((loaded.address, loaded.hash), (0x2000_0000, hash));
    assert_eq!(loaded.code.len(), 16, "the prologue and two instructions");
    assert_eq!(fetch_call(&loaded).expect("call"), Some(4));
    memory.put(0x3000_0000, &program(&[S_ENDPGM], 9));
    let plain = load(0x3000_0000, &memory).expect("load");
    assert_eq!(fetch_call(&plain).expect("no call"), None);
}

/// What is not a program stops by name: a wrong first word, a missing record, unmapped memory.
#[test]
fn what_is_not_a_program_is_refused_by_address() {
    let memory = Memory::default();
    memory.put(0x4000, &[0x7e00_0280, 0]);
    let error = load(0x4000, &memory).expect_err("no prologue");
    let text = error.to_string();
    assert!(
        text.contains("0x4000") && text.contains("0x7e000280"),
        "{text}"
    );
    let mut broken = program(&[S_ENDPGM], 9);
    let record = broken.len() - 7;
    broken[record] = 0;
    memory.put(0x5000, &broken);
    let text = load(0x5000, &memory).expect_err("no record").to_string();
    assert!(text.contains("no binary-info record"), "{text}");
    assert!(load(0x9000, &memory).is_err(), "unmapped");
}

/// A fetch shader is read piece by piece until its return; one that never returns stops by
/// name.
#[test]
fn a_fetch_shader_is_read_to_its_return() {
    let memory = Memory::default();
    // s_load_dwordx4 s[4:7], s[2:3], 0; s_waitcnt; buffer_load_format_xyzw v[4:7], v0,
    // s[4:7] idxen; s_setpc_b64 s[0:1]
    let code = [
        0xc082_0300,
        0xbf8c_007f,
        0xe00c_2000,
        0x8001_0400,
        0xbe80_2000,
    ];
    memory.put(0x6000, &code);
    memory.put(0x6000 + 20, &[0; 0x400]);
    let fetch = load_fetch(0x6000, &memory).expect("fetch");
    assert_eq!(fetch.code_bytes, 20);
    assert_eq!(fetch.attributes.len(), 1);
    let attribute = fetch.attributes[0];
    assert_eq!((attribute.register, attribute.components), (4, 4));
    assert_eq!((attribute.table_register, attribute.table_dword), (2, 0));
    memory.put(0x8000, &[0xbf8c_007f; 0x800]);
    let text = load_fetch(0x8000, &memory)
        .expect_err("no return")
        .to_string();
    assert!(text.contains("the fetch shader at 0x8000"), "{text}");
}
