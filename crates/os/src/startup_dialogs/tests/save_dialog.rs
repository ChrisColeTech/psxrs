use super::*;
use crate::{Backend, BoundCall, Registry, RegistryError, Value};
use std::cell::RefCell;

const AT: u64 = 0x1000;
const LIST: u64 = AT + 152;
const NEW: u64 = LIST + 96;
const SUB: u64 = NEW + 56;
const DIRS: u64 = SUB + 48;
const SECRET: u64 = 0xdead_beef;

struct Memory {
    bytes: Vec<u8>,
    queries: RefCell<Vec<(u64, u64)>>,
    reads: RefCell<Vec<(u64, usize)>>,
    denied: Option<u64>,
}

impl Memory {
    fn request(mode: u32) -> Self {
        let mut m = Self {
            bytes: vec![0; (DIRS - AT + 64) as usize],
            queries: RefCell::default(),
            reads: RefCell::default(),
            denied: None,
        };
        m.pointer(AT, 48);
        m.word(AT + 48, 152);
        m.word(AT + 52, mode);
        m.word(AT + 56, 1);
        m.pointer(AT + 72, LIST);
        m.pointer(AT + 112, SECRET);
        m.word(LIST, 123456789);
        m.pointer(LIST + 8, SECRET);
        m.pointer(LIST + 16, DIRS);
        m.word(LIST + 24, 2);
        m.pointer(LIST + 32, NEW);
        m.word(LIST + 40, 4);
        m.pointer(NEW, SECRET);
        m.pointer(NEW + 8, SECRET);
        m.pointer(NEW + 16, SECRET);
        m
    }

    fn word(&mut self, address: u64, value: u32) {
        let start = (address - AT) as usize;
        self.bytes[start..start + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn pointer(&mut self, address: u64, value: u64) {
        let start = (address - AT) as usize;
        self.bytes[start..start + 8].copy_from_slice(&value.to_le_bytes());
    }
}

impl Args for Memory {
    fn integer(&self, index: usize) -> Option<u64> {
        (index == 0).then_some(AT)
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn is_mapped(&self, address: u64, size: u64) -> Result<bool, RegistryError> {
        self.queries.borrow_mut().push((address, size));
        Ok(address >= AT && address + size <= AT + self.bytes.len() as u64)
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let n = bytes.len();
        assert!(
            self.queries
                .borrow()
                .iter()
                .any(|&(base, len)| { address >= base && address + n as u64 <= base + len })
        );
        self.reads.borrow_mut().push((address, n));
        if self.denied == Some(address) {
            return Err(RegistryError::new(
                "private",
                "secret-path",
                "secret-detail",
            ));
        }
        let start = (address - AT) as usize;
        bytes.copy_from_slice(&self.bytes[start..start + n]);
        Ok(())
    }
}

#[test]
fn list_counts_requested_slots_without_reading_user_names_or_payloads() {
    let m = Memory::request(1);
    let line = Probe::configured(Some("1")).line(&m, AT).unwrap();
    for text in [
        "mode=1 display=1",
        "detail=list",
        "items=present",
        "slots=2 span=mapped",
        "new=present new_title=true new_icon=true",
        "focus=4",
        "user_data_set=true",
    ] {
        assert!(line.contains(text), "{line}");
    }
    for hidden in ["123456789", "deadbeef", "3735928559", "0x", "4096"] {
        assert!(!line.contains(hidden));
    }
    assert!(m.queries.borrow().contains(&(DIRS, 64)));
    assert!(
        m.reads
            .borrow()
            .iter()
            .all(|&(a, n)| a + n as u64 <= DIRS && a != LIST)
    );
    assert!(!m.queries.borrow().iter().any(|&(p, _)| p == SECRET));
}

#[test]
fn empty_list_can_still_offer_new_and_absent_items_are_distinct() {
    let mut m = Memory::request(1);
    m.word(LIST + 24, 0);
    m.pointer(LIST + 16, 0);
    let s = decode(&m, AT).unwrap();
    assert!(s.contains("dirs=false slots=0 span=empty new=present"));
    m.pointer(LIST + 32, 0);
    assert!(decode(&m, AT).unwrap().contains("new=absent"));
    m.pointer(AT + 72, 0);
    assert!(decode(&m, AT).unwrap().contains("items=absent"));
}

#[test]
fn messages_only_read_the_active_descriptor_and_never_its_content() {
    for (mode, offset, expected) in [
        (2, 80, "user buttons=1 type=0 text_set=true"),
        (3, 88, "system type=1"),
        (4, 96, "detail=error"),
        (5, 104, "progress type=1 system=2 text_set=true"),
    ] {
        let mut m = Memory::request(mode);
        m.word(AT + 56, 2);
        for field in [80, 88, 96, 104] {
            m.pointer(AT + field, if field == offset { SUB } else { SECRET });
        }
        m.word(SUB, 1);
        m.pointer(SUB + 8, SECRET);
        m.word(SUB + 16, 2);
        let s = decode(&m, AT).unwrap();
        assert!(s.contains(expected) && s.contains("display=2"), "{s}");
        assert!(!m.queries.borrow().iter().any(|&(p, _)| p == SECRET));
    }
}

#[test]
fn invalid_spans_and_sizes_never_trigger_nested_reads() {
    let mut m = Memory::request(1);
    for bad in [0, 1, u64::MAX - 8, AT + m.bytes.len() as u64 - 151] {
        assert!(decode(&m, bad).is_err());
    }
    assert!(m.reads.borrow().is_empty());
    m.word(AT + 48, 151);
    assert_eq!(decode(&m, AT), Err("size"));
    m.word(AT + 48, 152);
    m.pointer(AT, 48 + (1 << 32));
    assert_eq!(decode(&m, AT), Err("size"));
    m.pointer(AT, 48);
    m.word(AT + 56, 99);
    assert_eq!(decode(&m, AT), Err("mode-or-display"));
    m.word(AT + 56, 1);
    m.word(AT + 52, 0);
    assert_eq!(decode(&m, AT), Err("mode-or-display"));
    assert!(m.reads.borrow().iter().all(|&(a, _)| a < LIST));
}

#[test]
fn invalid_nested_pointers_and_large_counts_are_not_empty_lists() {
    let mut m = Memory::request(2);
    m.pointer(AT + 80, DIRS + 17);
    m.pointer(AT + 120, u64::MAX);
    m.pointer(LIST + 32, DIRS + 9);
    m.pointer(LIST + 16, DIRS + 1);
    let line = decode(&m, AT).unwrap();
    assert!(line.contains("detail=unmapped") && line.contains("option_back=invalid-pointer"));
    assert!(line.contains("slots=2 span=unmapped new=unmapped"));
    m.word(LIST + 24, u32::MAX);
    assert!(decode(&m, AT).unwrap().contains("span=over-budget"));
    assert!(m.queries.borrow().iter().all(|&(_, n)| n <= REQUEST));
    m.pointer(AT + 72, u64::MAX - 1);
    assert!(decode(&m, AT).unwrap().contains("items=invalid-pointer"));
    m.pointer(AT + 72, DIRS);
    assert!(decode(&m, AT).unwrap().contains("items=unmapped"));
}

#[test]
fn disabled_and_exhausted_probes_never_touch_memory() {
    let mut m = Memory::request(1);
    for setting in [None, Some("0"), Some("true"), Some("01")] {
        assert!(Probe::configured(setting).line(&m, AT).is_none());
    }
    assert!(m.queries.borrow().is_empty() && m.reads.borrow().is_empty());
    let probe = Probe::configured(Some("1"));
    m.denied = Some(AT + 52);
    for i in 1..=LIMIT {
        let line = probe.line(&m, AT).unwrap();
        assert_eq!(
            line,
            format!("save-dialog sample={i}/4 unknown=unreadable\n")
        );
    }
    m.queries.borrow_mut().clear();
    m.reads.borrow_mut().clear();
    assert!(probe.line(&m, AT).is_none());
    assert!(m.queries.borrow().is_empty() && m.reads.borrow().is_empty());
}

#[test]
fn registered_open_still_refuses_by_name_without_finishing() {
    let mut registry = Registry::default();
    let service = crate::startup_common_dialog::register(&mut registry).unwrap();
    super::super::register(&mut registry, service).unwrap();
    let m = Memory::request(1);
    let call = |library, nid| {
        registry.call_bound(
            &registry.bind(library, nid),
            BoundCall {
                backend: Backend::Lift,
                thread: 1,
                caller: 0,
                args: &m,
            },
        )
    };
    assert_eq!(
        call("libSceCommonDialog", "uoUpLGNkygk"),
        Ok(Value::Integer(0))
    );
    let save = |nid| call("libSceSaveDataDialog", nid);
    assert_eq!(save("s9e3+YpRnzw"), Ok(Value::Integer(0)));
    let error = save("4tPhsP6FpDI").unwrap_err();
    assert_eq!(error.kind, "sceSaveDataDialogOpen");
    assert!(error.detail.contains("no surface"));
    assert_eq!(save("KK3Bdg1RWK0"), Ok(Value::Integer(1)));
    assert_eq!(save("yEiJ-qqr6Cg"), Ok(Value::Integer(0x80b8_0005)));
}
