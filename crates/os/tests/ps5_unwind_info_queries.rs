#![allow(clippy::expect_used)]

//! The unwinder's module query, under both its names.

mod support;

use std::sync::{Arc, Mutex};

use os::ModuleRecord;
use support::{fixture_memory, fixture_registry, query, vec_memory};

const INFO: u64 = 0x1000;
const BYTES: usize = 0x130;
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NO_SUCH: u64 = 0x8002_0003;

fn word(memory: &Mutex<Vec<u8>>, offset: u64) -> u64 {
    let mut bytes = [0; 8];
    vec_memory::read(memory, INFO + offset, &mut bytes).expect("word");
    u64::from_le_bytes(bytes)
}

#[test]
fn the_module_that_holds_an_address_is_described() {
    let modules = vec![
        ModuleRecord {
            name: "eboot.bin".to_owned(),
            segments: vec![(0x1_4000_0000, 0x1000, 5), (0x1_4000_4000, 0x800, 6)],
            eh_frame: Some((0x1_4000_0100, 0x40, 0x1_4000_0140, 0x300)),
            ..ModuleRecord::default()
        },
        ModuleRecord {
            name: "libc.sprx".to_owned(),
            segments: vec![(0x1_5000_0000, 0x2000, 5)],
            ..ModuleRecord::default()
        },
    ];
    let mut registry = fixture_registry();
    os::register_ps5(&mut registry, modules).expect("ps5");
    for (library, nid) in [
        ("libkernel", "RpQJJVKTiFM"),
        ("libSceSysmodule", "4fU5yvOkVG4"),
    ] {
        let memory = Arc::clone(&fixture_memory(0x200));
        let ask = |address, flags, info| {
            query(&registry, library, nid, vec![address, flags, info], &memory)
        };
        let resize = |size: usize| {
            let size = (size as u64).to_le_bytes();
            vec_memory::write(&memory, INFO, &size).expect("size");
        };
        assert_eq!(ask(0x1_4000_0010, 1, 0), FAULT);
        assert_eq!(ask(0x1_4000_0010, 1, 0x9000_0000), FAULT);
        resize(BYTES - 1);
        assert_eq!(ask(0x1_4000_0010, 1, INFO), INVALID);
        resize(BYTES);
        assert_eq!(ask(0x1_6000_0000, 1, INFO), NO_SUCH);
        // Between two segments is still inside the module; its end is not.
        assert_eq!(ask(0x1_4000_4800, 1, INFO), NO_SUCH);
        assert_eq!(ask(0x1_4000_2000, 1, INFO), 0);
        let mut name = [0; 10];
        vec_memory::read(&memory, INFO + 8, &mut name).expect("name");
        assert_eq!(&name, b"eboot.bin\0");
        let fields = [0, 0x108, 0x110, 0x118, 0x120, 0x128].map(|at| word(&memory, at));
        let expected = [
            BYTES as u64,
            0x1_4000_0100,
            0x1_4000_0140,
            0x300,
            0x1_4000_0000,
            0x4800,
        ];
        assert_eq!(fields, expected);
        // A module without unwind records has none to point at.
        assert_eq!(ask(0x1_5000_0000, 0, INFO), 0);
        let fields = [0x108, 0x110, 0x118, 0x120, 0x128].map(|at| word(&memory, at));
        assert_eq!(fields, [0, 0, 0, 0x1_5000_0000, 0x2000]);
        assert_eq!(ask(0x1_5000_0000, 3, INFO), INVALID);
        assert_eq!([word(&memory, 0), word(&memory, 0x120)], [0, 0]);
    }
}
