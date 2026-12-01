#![allow(clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use support::{fixture_memory, fixture_registry, query};

const RUDP: &str = "libSceRudp";
const NOT_INITIALIZED: u64 = 0x8077_0001;
const INVALID_CONTEXT: u64 = 0x8077_0003;
const INVALID_ARGUMENT: u64 = 0x8077_0004;
const INIT: &str = "amuBfI-AQc4";
const END: &str = "3hBvwqEwqj8";
const CREATE: &str = "CAbbX6BuQZ0";

/// The library starts on an aligned pool of at least 0xC58 bytes, contexts are objects with
/// ids, options and a status, and no connection is ever made.
#[test]
fn rudp_contexts_exist_and_never_connect() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x200);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, RUDP, nid, integers, &memory);
    let word = |offset: usize| {
        let memory = memory.lock().expect("memory");
        u32::from_le_bytes(memory[offset..offset + 4].try_into().expect("four bytes"))
    };

    assert_eq!(call(CREATE, vec![0, 0, 0x1000]), NOT_INITIALIZED);
    assert_eq!(call("+BJ9svDmjYs", vec![]), NOT_INITIALIZED);
    assert_eq!(call(INIT, vec![0, 0x4000]), INVALID_ARGUMENT);
    assert_eq!(call(INIT, vec![0x20_0000, 0]), INVALID_ARGUMENT);
    assert_eq!(call(INIT, vec![0x20_0000, 0xc57]), 0x8077_0007);
    assert_eq!(call(INIT, vec![0x20_0004, 0x4000]), 0x8077_0007);
    assert_eq!(call(INIT, vec![0x20_0000, 0xc58]), 0);
    assert_eq!(call(INIT, vec![0x20_0000, 0xc58]), 0x8077_0002);
    assert_eq!(call("6PBNpsgyaxw", vec![0x8000, 700]), 0);
    assert_eq!(call("+BJ9svDmjYs", vec![]), 0);
    assert_eq!(call("SUEVes8gvmw", vec![0x5000, 0]), 0);

    assert_eq!(call(CREATE, vec![0x5000, 0, 0]), INVALID_ARGUMENT);
    memory.lock().expect("memory")[..8].fill(0xff);
    assert_eq!(call(CREATE, vec![0x5000, 0, 0x1000]), 0);
    assert_eq!(call(CREATE, vec![0x5000, 0, 0x1004]), 0);
    assert_eq!((word(0), word(4)), (0, 1));
    assert_eq!(call("l4SLBpKUDK4", vec![1, 128, 40, 0]), 0);
    assert_eq!(call("l4SLBpKUDK4", vec![2, 128, 40, 0]), INVALID_CONTEXT);
    assert_eq!(call("szEVu+edXV4", vec![1, 0, 16, 0]), INVALID_ARGUMENT);
    assert_eq!(call("szEVu+edXV4", vec![1, 0x1010, 16, 0]), 0x8077_000a);
    assert_eq!(call("KaPL3fbTLCA", vec![1, 0x1010, 8, 0]), 0x8077_0009);
    assert_eq!(call("rZqWV3eXgOA", vec![1, 0x1010, 8, 0, 0]), 0x8077_0009);
    assert_eq!(call("Px0miD2LuW0", vec![1]), 0);
    assert_eq!(call("fRc1ahQppR4", vec![1]), 0x8077_0011);
    assert_eq!(call("sAZqO2+5Qqo", vec![9]), INVALID_CONTEXT);

    // Options: a context starts with the library's values; a set value is read back.
    const SET: &str = "0yzYdZf0IwE";
    const GET: &str = "mCQIhSmCP6o";
    assert_eq!(call(GET, vec![1, 1, 0x1020, 4]), 0);
    assert_eq!(word(0x20), 1346);
    assert_eq!(call(GET, vec![1, 9, 0x1020, 4]), 0);
    assert_eq!(word(0x20), 60000);
    assert_eq!(call(GET, vec![1, 0, 0x1020, 4]), 0x8077_0005);
    assert_eq!(call(GET, vec![1, 20, 0x1020, 4]), 0x8077_0005);
    assert_eq!(call(GET, vec![1, 13, 0x1020, 4]), 0x8077_0005);
    assert_eq!(call(GET, vec![1, 1, 0, 4]), INVALID_ARGUMENT);
    assert_eq!(call(GET, vec![1, 1, 0x1020, 8]), INVALID_ARGUMENT);
    assert_eq!(call(GET, vec![7, 1, 0x1020, 4]), INVALID_CONTEXT);
    memory.lock().expect("memory")[0x24..0x28].copy_from_slice(&1200u32.to_le_bytes());
    assert_eq!(call(SET, vec![1, 1, 0x1024, 4]), 0);
    assert_eq!(call(SET, vec![1, 13, 0x1024, 4]), 0);
    assert_eq!(call(GET, vec![1, 1, 0x1020, 4]), 0);
    assert_eq!(word(0x20), 1200);
    assert_eq!(call(GET, vec![0, 1, 0x1020, 4]), 0);
    assert_eq!(word(0x20), 1346, "the other context keeps its own value");

    // Status: the context count at 0x64, the rest zero; a context's status is cleared.
    memory.lock().expect("memory")[0x40..0x140].fill(0xee);
    assert_eq!(call("i3STzxuwPx0", vec![0, 0xf8]), INVALID_ARGUMENT);
    assert_eq!(call("i3STzxuwPx0", vec![0x1040, 0xf9]), INVALID_ARGUMENT);
    assert_eq!(call("i3STzxuwPx0", vec![0x1040, 0xf8]), 0);
    assert_eq!(
        (word(0x40), word(0x40 + 0x64), word(0x40 + 0xf4)),
        (0, 2, 0)
    );
    assert_eq!(word(0x40 + 0xf8), 0xeeee_eeee);
    memory.lock().expect("memory")[0x40..0x60].fill(0xee);
    assert_eq!(call("wIJsiqY+BMk", vec![1, 0x1040, 16]), 0);
    assert_eq!((word(0x4c), word(0x50)), (0, 0xeeee_eeee));
    assert_eq!(call("wIJsiqY+BMk", vec![5, 0x1040, 16]), INVALID_CONTEXT);

    assert_eq!(call("OMYRTU0uc4w", vec![0]), 0);
    assert_eq!(call("OMYRTU0uc4w", vec![0]), INVALID_CONTEXT);
    assert_eq!(call(END, vec![]), 0);
    assert_eq!(call(END, vec![]), NOT_INITIALIZED);
    assert_eq!(call("Px0miD2LuW0", vec![1]), NOT_INITIALIZED);
    // Ids go on counting across an end.
    assert_eq!(call(INIT, vec![0x20_0000, 0x4000]), 0);
    assert_eq!(call(CREATE, vec![0, 0, 0x1000]), 0);
    assert_eq!(word(0), 2);
}

/// A poll holds contexts up to its capacity; a wait reports no event after its timeout.
#[test]
fn a_poll_wait_runs_out_its_timeout_with_no_event() {
    const POLL: &str = "MVbmLASjn5M";
    const CONTROL: &str = "haMpc7TFx0A";
    const WAIT: &str = "M6ggviwXpLs";
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, RUDP, nid, integers, &memory);

    assert_eq!(call(POLL, vec![4]), NOT_INITIALIZED);
    assert_eq!(call(INIT, vec![0x20_0000, 0x4000]), 0);
    assert_eq!(call(CREATE, vec![0, 0, 0x1000]), 0);
    assert_eq!(call(CREATE, vec![0, 0, 0x1000]), 0);
    assert_eq!(call(POLL, vec![0]), INVALID_ARGUMENT);
    assert_eq!(call(POLL, vec![1]), 1);
    assert_eq!(call(POLL, vec![4]), 2);

    assert_eq!(call(CONTROL, vec![1, 0, 0, 3]), INVALID_ARGUMENT);
    assert_eq!(call(CONTROL, vec![1, 4, 0, 3]), INVALID_ARGUMENT);
    assert_eq!(call(CONTROL, vec![9, 1, 0, 3]), 0x8077_001f);
    assert_eq!(call(CONTROL, vec![1, 1, 5, 3]), INVALID_CONTEXT);
    assert_eq!(call(CONTROL, vec![1, 2, 0, 3]), INVALID_CONTEXT);
    assert_eq!(call(CONTROL, vec![1, 1, 0, 3]), 0);
    assert_eq!(call(CONTROL, vec![1, 1, 1, 3]), 0x8077_0020);
    assert_eq!(call(CONTROL, vec![2, 1, 0, 3]), 0);
    assert_eq!(call(CONTROL, vec![2, 1, 0, 3]), INVALID_CONTEXT);
    assert_eq!(call(CONTROL, vec![2, 2, 0, 1]), 0);
    assert_eq!(call(CONTROL, vec![2, 3, 0, 0]), 0);
    assert_eq!(call(CONTROL, vec![2, 3, 0, 0]), INVALID_CONTEXT);
    // A terminated context leaves its polls.
    assert_eq!(call("OMYRTU0uc4w", vec![0]), 0);
    assert_eq!(call(CONTROL, vec![1, 1, 1, 3]), 0);

    assert_eq!(call(WAIT, vec![1, 0, 4, 0]), INVALID_ARGUMENT);
    assert_eq!(call(WAIT, vec![1, 0x1010, 0, 0]), INVALID_ARGUMENT);
    assert_eq!(call(WAIT, vec![1, 0x1010, 0x1000, 0]), INVALID_ARGUMENT);
    assert_eq!(call(WAIT, vec![9, 0x1010, 4, 0]), 0x8077_001f);
    assert_eq!(call(WAIT, vec![1, 0x1010, 4, 0]), 0);
    let before = Instant::now();
    assert_eq!(call(WAIT, vec![1, 0x1010, 4, 30_000]), 0);
    assert!(before.elapsed() >= Duration::from_millis(30));
    assert!(before.elapsed() < Duration::from_secs(5));
}
