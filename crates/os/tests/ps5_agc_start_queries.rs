#![allow(clippy::expect_used)]

//! AGC start-up: the register-defaults objects, walked the way a title walks them, the
//! console's mode, and the resource registration a retail console does not have.

mod support;

use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry, RegistryError, Value};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

const AGC: &str = "libSceAgc";
const DRIVER: &str = "libSceAgcDriver";
const INIT: &str = "23LRUSvYu1M";
const PUBLIC: &str = "2JtWUUiYBXs";
const INTERNAL: &str = "wRbq6ZjNop4";
const TRINITY: &str = "BfBDZGbti7A";
const STATE: u64 = 0x1100;

type Memory = Arc<Mutex<Vec<u8>>>;

fn call(
    registry: &Registry,
    memory: &Memory,
    (module, nid): (&str, &str),
    integers: &[u64],
) -> Result<u64, RegistryError> {
    let args = QueryArgs {
        integers: integers.to_vec(),
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call)? {
        Value::Integer(value) => Ok(value),
        Value::Float(_) => unreachable!("integer result"),
    }
}

fn word(memory: &Memory, address: u64) -> u32 {
    let mut bytes = [0; 4];
    vec_memory::read(memory, address, &mut bytes).expect("word");
    u32::from_le_bytes(bytes)
}

fn wide(memory: &Memory, address: u64) -> u64 {
    u64::from(word(memory, address)) | u64::from(word(memory, address + 4)) << 32
}

/// The first `(register, value)` of the group with `key`, found as the title finds it.
fn group(memory: &Memory, object: u64, key: u32) -> Option<(u32, u32)> {
    let types = wide(memory, object + 0x30);
    let count = u64::from(word(memory, object + 0x38));
    let entry = (0..count)
        .map(|index| types + index * 12)
        .find(|entry| word(memory, *entry) == key)?;
    assert_eq!(word(memory, entry + 8), 0);
    let place = word(memory, entry + 4);
    let groups = wide(memory, object + u64::from(place & 3) * 8);
    let run = wide(memory, groups + u64::from(place & 0x3fc) * 2);
    Some((word(memory, run), word(memory, run + 4)))
}

#[test]
fn the_defaults_are_walked_by_key() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    let before = memory.lock().expect("memory").len();
    let agc = |nid, integers: &[u64]| call(&registry, &memory, (AGC, nid), integers);
    assert_eq!(agc(INIT, &[STATE, 13]), Ok(0));
    assert!(memory.lock().expect("memory").len() > before, "built");
    assert_eq!(word(&memory, STATE), 0, "the state is not written");
    let built = memory.lock().expect("memory").len();
    let public = agc(PUBLIC, &[13]).expect("public");
    let internal = agc(INTERNAL, &[13]).expect("internal");
    assert_eq!(agc(PUBLIC, &[13]), Ok(public), "one object");
    assert_eq!(memory.lock().expect("memory").len(), built, "built once");
    let counts = |object| [0, 1, 2, 3].map(|at| word(&memory, object + 0x20 + at * 4));
    assert_eq!(counts(public), [488, 162, 56, 0]);
    assert_eq!(counts(internal), [8, 12, 1, 6]);
    assert_eq!(word(&memory, public + 0x38), 137);
    assert_eq!(word(&memory, internal + 0x38), 24);
    assert_eq!(wide(&memory, public + 24), 0, "no groups, no pointer");
    // The title's first key, one per table, and the last type.
    assert_eq!(
        group(&memory, public, 0xe24f_806d),
        Some((0x202, 0xcc_0010))
    );
    assert_eq!(group(&memory, public, 0x5d6e_3ec7), Some((0x212, 0)));
    assert_eq!(group(&memory, public, 0x19e9_3e85), Some((0x41f, 0)));
    assert_eq!(group(&memory, public, 0x036a_c8a6), Some((0x25c, 0)));
    // Two registers version 13 sets differently from version 10 and version 11.
    let run = wide(&memory, public);
    let value = |index: u64| {
        let pair = wide(&memory, run + index * 8);
        (word(&memory, pair), word(&memory, pair + 4))
    };
    assert_eq!(value(9), (0x201, 0x1_0000));
    assert_eq!(group(&memory, internal, 0xe27f_8fe6), Some((0x81, 1)));
    assert_eq!(group(&memory, internal, 0x31f3_4b9f), Some((0x26c, 0)));
    assert_eq!(group(&memory, internal, 0x1234_5678), None);
}

#[test]
fn a_getter_builds_the_defaults_and_another_version_stops_by_name() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    let agc = |nid, integers: &[u64]| call(&registry, &memory, (AGC, nid), integers);
    let before = memory.lock().expect("memory").len();
    for (nid, integers) in [(INIT, &[STATE, 14][..]), (PUBLIC, &[12]), (INTERNAL, &[0])] {
        let error = agc(nid, integers).expect_err("another version");
        assert_eq!(error.kind, "Unimplemented");
        assert!(error.detail.contains("only 13"), "{error}");
    }
    assert_eq!(memory.lock().expect("memory").len(), before);
    let internal = agc(INTERNAL, &[13]).expect("internal");
    assert_eq!(word(&memory, internal + 0x20), 8);
}

#[test]
fn a_base_console_is_not_in_trinity_mode() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    vec_memory::write(&memory, STATE, &[0xff; 2]).expect("fill");
    let mode = |address| call(&registry, &memory, (AGC, TRINITY), &[address]);
    assert_eq!(mode(STATE), Ok(0));
    assert_eq!(word(&memory, STATE), 0xff00, "one byte");
    assert!(mode(0).is_err());
}

#[test]
fn resource_registration_is_unavailable_and_writes_nothing() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    vec_memory::write(&memory, STATE, &[0xff; 4]).expect("fill");
    for nid in ["X-Nm5KLREeg", "W5z4eZrjEas"] {
        let answer = query(&registry, DRIVER, nid, vec![STATE, 0x1200], &memory);
        assert_eq!(answer, 0x8a6c_9018);
        assert_eq!(word(&memory, STATE), u32::MAX);
    }
}
