#![allow(clippy::expect_used)]

//! A title's additional content when none is installed.

#[allow(dead_code)]
mod support;

use std::sync::Arc;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceAppContent";
const CALLS: [(&str, &str); 2] = [
    ("m47juOmH0VE", "sceAppContentGetAddcontInfo"),
    ("XTWR0UXvcgs", "sceAppContentGetEntitlementKey"),
];
const LABEL: u64 = 0x1040;
const OUT: u64 = 0x1080;

#[test]
fn there_is_no_entitlement_and_nothing_is_written() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    for (nid, name) in CALLS {
        let args = QueryArgs {
            integers: vec![0, LABEL, OUT],
            memory: Arc::clone(&memory),
        };
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module: LIBRARY,
            nid,
            caller: 0x4000,
            args: &args,
        };
        let error = registry.call(call).expect_err("before Initialize");
        let text = error.to_string();
        assert!(text.contains(name) && text.contains("Initialize"), "{text}");
    }
    let call = |nid: &str, arguments: [u64; 3]| {
        query(&registry, LIBRARY, nid, arguments.to_vec(), &memory)
    };
    assert_eq!(call("R9lA82OraNs", [0x1000, 0x1010, 0]), 0);
    memory.lock().expect("memory").fill(0xa5);
    memory.lock().expect("memory")[0x40..0x50].copy_from_slice(b"ADDCONT000000001");
    let before = memory.lock().expect("memory").clone();
    for (nid, name) in CALLS {
        assert_eq!(call(nid, [0, LABEL, OUT]), 0x80d9_0007, "{name}");
        assert_eq!(call(nid, [0, 0, OUT]), 0x80d9_0002, "{name}");
        assert_eq!(call(nid, [0, LABEL, 0]), 0x80d9_0002, "{name}");
    }
    assert_eq!(*memory.lock().expect("memory"), before);
}
