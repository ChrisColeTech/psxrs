#![allow(clippy::expect_used)]

//! libSceVoice never initialized (NOT_INITIALIZED); libSceImeDialog with no dialog shown: an
//! open stops by name, nothing runs, and the panel is sized from its parameter (rps5e).

#[allow(dead_code)]
mod support;

use std::sync::Arc;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

const IME: &str = "libSceImeDialog";
const PANEL: &str = "CRD+jSErEJQ";
const PARAM: u64 = 0x1000;
const EXTENDED: u64 = 0x1080;
const WIDTH: u64 = 0x1180;
const HEIGHT: u64 = 0x1184;

#[test]
fn voice_is_never_initialized() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    for nid in ["54phPH2LZls", "b7kJI+nx2hg", "cJLufzou6bc"] {
        let answer = query(&registry, "libSceVoice", nid, vec![1, 0x1000], &memory);
        assert_eq!(answer, 0x804e_0801, "{nid}");
    }
}

#[test]
fn no_ime_dialog_runs_and_its_panel_is_sized() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x200));
    let call = |nid, integers| query(&registry, IME, nid, integers, &memory);
    let put = |at, word: u32| vec_memory::write(&memory, at, &word.to_le_bytes()).expect("put");
    let size = || {
        let mut bytes = [0u8; 8];
        vec_memory::read(&memory, WIDTH, &mut bytes).expect("size");
        let half = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("4"));
        (half(0), half(4))
    };
    assert_eq!(call("IADmD4tScBY", vec![]), 0, "status NONE");
    assert_eq!(call("x01jxu+vxlc", vec![0x1100]), 0x80bc_0107);
    assert_eq!(call("gyTyVn+bXMw", vec![]), 0x80bc_0107);
    assert_eq!(call("NUeBrN7hzf0", vec![0, 0]), 0x80bc_0031);
    let args = QueryArgs {
        integers: vec![PARAM, 0],
        memory: Arc::clone(&memory),
    };
    let open = Call {
        backend: Backend::Native,
        thread: 1,
        module: IME,
        nid: "NUeBrN7hzf0",
        caller: 0x4000,
        args: &args,
    };
    let error = registry.call(open).expect_err("no dialog is shown");
    assert!(error.to_string().contains("sceImeDialogInit"), "{error}");

    assert_eq!(call(PANEL, vec![PARAM, 0, WIDTH, HEIGHT]), 0);
    assert_eq!(size(), (793, 528));
    put(PARAM + 0x20, 0x4001); // multi-line, over 2K
    assert_eq!(call(PANEL, vec![PARAM, 0, WIDTH, HEIGHT]), 0);
    assert_eq!(size(), (1586, 1256));
    put(PARAM + 4, 4); // numbers, a hidden key panel with an external keyboard
    put(PARAM + 0x20, 0x10);
    put(EXTENDED, 0x400);
    assert_eq!(call(PANEL, vec![PARAM, EXTENDED, WIDTH, HEIGHT]), 0);
    assert_eq!(size(), (370, 102));
    put(EXTENDED + 0x28, 4);
    let bad = call(PANEL, vec![PARAM, EXTENDED, WIDTH, HEIGHT]);
    assert_eq!(bad, 0x80bc_001c, "priority 4");
    put(PARAM + 4, 5);
    assert_eq!(call(PANEL, vec![PARAM, 0, WIDTH, HEIGHT]), 0x80bc_0011);
    put(PARAM + 4, 0);
    put(PARAM + 0x20, 0x400);
    assert_eq!(call(PANEL, vec![PARAM, 0, WIDTH, HEIGHT]), 0x80bc_0015);
    put(PARAM + 0x20, 0);
    put(PARAM + 0xc, 2);
    assert_eq!(call(PANEL, vec![PARAM, 0, WIDTH, HEIGHT]), 0x80bc_0012);
    assert_eq!(call(PANEL, vec![PARAM, 0, 0, HEIGHT]), 0x80bc_0031);
}
