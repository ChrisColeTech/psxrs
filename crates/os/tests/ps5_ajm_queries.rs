#![allow(clippy::expect_used)]

//! libSceAjm's contexts and modules: contexts count from 1, a module needs a context and a
//! codec the console names, MP3 and Opus register, and a codec psxrs has no decoder for
//! (ATRAC9 here) stops the run by name.

#[allow(dead_code)]
mod support;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceAjm";
const INITIALIZE: &str = "dl+4eHSzUu4";
const FINALIZE: &str = "MHur6qCsUus";
const REGISTER: &str = "Q3dyFuwGn64";
const UNREGISTER: &str = "Wi7DtlLV+KI";
const OUT: u64 = 0x1000;

#[test]
fn contexts_count_from_one_and_modules_check_context_then_codec() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |nid, arguments| query(&registry, LIBRARY, nid, arguments, &memory);
    let context = |memory: &std::sync::Mutex<Vec<u8>>| {
        u32::from_le_bytes(
            memory.lock().expect("memory")[0..4]
                .try_into()
                .expect("u32"),
        )
    };
    assert_eq!(call(INITIALIZE, vec![0, 0]), 0x8093_0005, "no out");
    assert_eq!(call(INITIALIZE, vec![0, OUT]), 0);
    assert_eq!(context(&memory), 1);
    assert_eq!(call(INITIALIZE, vec![0, OUT]), 0);
    assert_eq!(context(&memory), 2);
    assert_eq!(
        call(REGISTER, vec![9, 0, 0]),
        0x8093_0002,
        "unknown context"
    );
    assert_eq!(
        call(REGISTER, vec![1, 5, 0]),
        0x8093_0005,
        "codec 5 is no codec"
    );
    assert_eq!(call(UNREGISTER, vec![1, 0]), 0);
    assert_eq!(call(FINALIZE, vec![2]), 0);
    assert_eq!(call(FINALIZE, vec![2]), 0x8093_0002, "already gone");

    assert_eq!(call(REGISTER, vec![1, 0, 0]), 0, "MP3");
    assert_eq!(call(REGISTER, vec![1, 24, 0]), 0, "Opus");
    let args = QueryArgs {
        integers: vec![1, 1, 0],
        memory: std::sync::Arc::clone(&memory),
    };
    let stopped = registry.call(Call {
        backend: Backend::Native,
        thread: 1,
        module: LIBRARY,
        nid: REGISTER,
        caller: 0x4000,
        args: &args,
    });
    let error = stopped.expect_err("ATRAC9 has no decoder");
    assert!(
        error.to_string().contains("codec 1 (ATRAC9 decoder)"),
        "{error}"
    );
}
