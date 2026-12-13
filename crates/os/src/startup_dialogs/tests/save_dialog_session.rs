use super::*;
use crate::{Backend, BoundCall, Registry};
use std::cell::{Cell, RefCell};

const REQUEST: u64 = 0x1000;
const ITEMS: u64 = 0x1100;
const NEW: u64 = 0x1200;
const RESULT_AT: u64 = 0x1400;
const DIR: u64 = 0x1500;
const PARAM: u64 = 0x1600;

struct Memory {
    at: Cell<u64>,
    bytes: RefCell<Vec<u8>>,
    readonly: Cell<u64>,
    writes: Cell<usize>,
}

impl Memory {
    fn set(&self, at: u64, value: u64) {
        let start = at as usize;
        self.bytes.borrow_mut()[start..start + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn new() -> Self {
        let mem = Self {
            at: Cell::new(REQUEST),
            bytes: RefCell::new(vec![0; 8192]),
            readonly: Cell::new(0),
            writes: Cell::new(0),
        };
        for (at, value) in [
            (REQUEST, 48),
            (REQUEST + 44, 0xc0d1_b109),
            (REQUEST + 48, 152 | 1 << 32),
            (REQUEST + 56, 1),
            (REQUEST + 64, 0x1300),
            (REQUEST + 72, ITEMS),
            (ITEMS, 0x1000_0000),
            (ITEMS + 16, u64::MAX),
            (ITEMS + 32, NEW),
            (ITEMS + 40, 4),
            (NEW + 8, 0x1350),
            (NEW + 16, 4),
            (0x1350, 0x1234),
            (RESULT_AT + 16, DIR),
            (RESULT_AT + 24, PARAM),
            (DIR, u64::MAX),
            (PARAM, 456),
        ] {
            mem.set(at, value);
        }
        mem
    }
}

impl Args for Memory {
    fn integer(&self, _: usize) -> Option<u64> {
        Some(self.at.get())
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn memory_protection(&self, at: u64) -> Result<Option<u32>, RegistryError> {
        Ok(Some(if self.readonly.get() == at { 1 } else { 3 }))
    }
    fn is_mapped(&self, at: u64, size: u64) -> Result<bool, RegistryError> {
        Ok(at >= REQUEST && at + size <= self.bytes.borrow().len() as u64)
    }
    fn read_memory(&self, at: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let start = at as usize;
        out.copy_from_slice(&self.bytes.borrow()[start..start + out.len()]);
        Ok(())
    }
    fn write_memory(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.writes.set(self.writes.get() + 1);
        let start = at as usize;
        self.bytes.borrow_mut()[start..start + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
}

fn icon(bytes: &[u8]) -> bool {
    bytes == [0x34, 0x12, 0, 0]
}

#[test]
fn rejects_other_modes_existing_slots_bad_pointers_and_icon_without_writes() {
    for (at, value) in [
        (REQUEST, 47),
        (REQUEST + 44, 0),
        (REQUEST + 48, 152 | 2 << 32),
        (REQUEST + 56, 2),
        (REQUEST + 64, 0),
        (REQUEST + 72, u64::MAX),
        (REQUEST + 80, 1),
        (ITEMS, 0),
        (ITEMS + 8, 1),
        (ITEMS + 24, 1),
        (ITEMS + 32, 0),
        (NEW, 1),
        (NEW + 8, 8190),
        (NEW + 16, u64::MAX),
        (0x1350, 0),
    ] {
        let mem = Memory::new();
        mem.set(at, value);
        assert!(abi::open(&mem, REQUEST, icon).is_err(), "{at}");
        assert_eq!(mem.writes.get(), 0);
    }
}

#[test]
fn every_output_is_checked_before_modifying_any() {
    for (dir, param, denied) in [
        (DIR, PARAM, DIR),
        (DIR, PARAM, PARAM),
        (DIR, PARAM, RESULT_AT),
        (DIR, DIR + 1, 0),
        (RESULT_AT + 70, PARAM, 0),
        (DIR, u64::MAX, 0),
        (DIR, 8191, 0),
    ] {
        let mem = Memory::new();
        mem.set(RESULT_AT + 16, dir);
        mem.set(RESULT_AT + 24, param);
        mem.readonly.set(denied);
        assert!(abi::write_result(&mem, RESULT_AT, true).is_err());
        assert_eq!(mem.writes.get(), 0);
    }
}

#[test]
fn save_dialog_polls_until_real_answer_then_returns_new_or_cancel() {
    let mut registry = Registry::default();
    let kernel =
        crate::register_kernel_with(&mut registry, 1 << 30, crate::silent_audio()).unwrap();
    let pad = Arc::new(PadInput::default());
    assert!(pad.enable_save_choices());
    let root = std::env::temp_dir().join(format!("choice-unused-{}", std::process::id()));
    kernel.attach_save_choices(pad.clone(), root, icon);
    let mem = Memory::new();
    let call = |library, nid| {
        registry.call_bound(
            &registry.bind(library, nid),
            BoundCall {
                backend: Backend::Lift,
                thread: 1,
                caller: 0,
                args: &mem,
            },
        )
    };
    let save = |nid| call(super::super::SAVE, nid);
    let ok = |n| Ok(Value::Integer(n));
    let open = || save("4tPhsP6FpDI");
    let poll = || save("KK3Bdg1RWK0");
    let result = || save("yEiJ-qqr6Cg");
    assert_eq!(open(), ok(super::super::INVALID_STATE));
    assert_eq!(call("libSceCommonDialog", "uoUpLGNkygk"), ok(0));
    assert_eq!(save("s9e3+YpRnzw"), ok(0));
    assert_eq!(
        call(super::super::MSG, "lDqxaY1UbEo"),
        ok(super::super::BUSY)
    );
    let mut prior = 0;
    for choice in [None, Some(0)] {
        mem.at.set(REQUEST);
        assert_eq!(open(), ok(0));
        let (generation, cancel) = pad.save_choice().unwrap();
        assert!(cancel && generation > prior);
        assert_eq!(open(), ok(super::super::INVALID_STATE));
        assert_eq!(result(), ok(super::super::NOT_FINISHED));
        assert!(!pad.answer_save_choice(prior, choice));
        assert!(!pad.answer_save_choice(generation, Some(1)));
        assert_eq!(poll(), ok(2));
        assert!(pad.answer_save_choice(generation, choice));
        assert!(pad.save_choice().is_none());
        assert!(!pad.answer_save_choice(generation, choice));
        assert_eq!(poll(), ok(3));
        mem.at.set(RESULT_AT);
        mem.set(DIR, u64::MAX);
        assert_eq!(result(), ok(0));
        let data = mem.bytes.borrow();
        assert_eq!(&data[0x1400..0x1404], &1u32.to_le_bytes());
        assert_eq!(data[0x1404], u8::from(choice.is_none()));
        assert_eq!(&data[0x1408..0x140c], &[0; 4]);
        assert_eq!(&data[0x1410..0x1418], &DIR.to_le_bytes());
        assert_eq!(&data[0x1418..0x1420], &PARAM.to_le_bytes());
        assert_eq!(&data[0x1500..0x1520], &[0; 32]);
        assert_eq!(&data[0x1600..0x1608], &456u64.to_le_bytes());
        prior = generation;
    }
    mem.at.set(REQUEST);
    mem.set(REQUEST + 120, 0x1380);
    mem.set(0x1380, 1);
    assert_eq!(open(), ok(0));
    let (generation, back) = pad.save_choice().unwrap();
    assert!(!back);
    assert!(!pad.answer_save_choice(generation, None));
    assert_eq!(poll(), ok(2));
    assert_eq!(save("YuH2FA7azqQ"), ok(0));
    assert_eq!(poll(), ok(0));
    assert!(pad.save_choice().is_none());
    assert!(!pad.answer_save_choice(generation, Some(0)));
    assert_eq!(call(super::super::MSG, "lDqxaY1UbEo"), ok(0));
}

#[test]
fn an_existing_destination_is_never_an_empty_root() {
    let s = SaveSession::new(Arc::default(), std::env::temp_dir(), icon);
    assert!(s.empty(OPEN).is_err());
}
