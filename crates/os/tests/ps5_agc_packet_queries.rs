#![allow(clippy::expect_used)]

//! AGC's packet builders, word by word: space and the buffer-full callback, register tables,
//! draws and their state, and the `NOP` subtypes around a frame. The expected words are
//! written out from the references' layouts, not computed by the code.

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{Agc, BUFFER, CALLBACK, PACKETS, USER, agc};

const NOP: &str = "LtTouSCZjHM";
const CONTEXT_STATE: &str = "qj7QZpgr9Uw";
const INSTANCES: &str = "tSBxhAPyytQ";

fn with_callback(words: u64, kept: u32, grow: Option<[u64; 2]>) -> Agc {
    let mut agc = agc(words, kept);
    agc.put_wide(BUFFER + 0x20, CALLBACK);
    agc.put_wide(BUFFER + 0x28, USER);
    agc.grow = grow;
    agc
}

#[test]
fn a_full_buffer_asks_the_title_for_space() {
    // Two words fit exactly; with one kept free they do not.
    let exact = agc(2, 0);
    exact.builds(INSTANCES, &[3], &[0xc000_2f00, 3]);
    assert_eq!(exact.call(INSTANCES, &[BUFFER, 3]), Ok(0), "no callback");
    assert_eq!(exact.position(), PACKETS + 8);
    let kept = agc(2, 1);
    assert_eq!(kept.call(INSTANCES, &[BUFFER, 3]), Ok(0));
    assert_eq!(kept.position(), PACKETS);
    // The callback is given what is needed and kept, and its new space is used.
    let place = PACKETS + 0x200;
    let grown = with_callback(1, 4, Some([place, place + 0x100]));
    assert_eq!(grown.call(INSTANCES, &[BUFFER, 9]), Ok(place));
    let calls = grown.calls.lock().expect("calls").clone();
    assert_eq!(calls, [(CALLBACK, [BUFFER, 2 + 4, USER, 0])]);
    assert_eq!(grown.words(place, 2), [0xc000_2f00, 9]);
    assert_eq!(grown.position(), place + 8);
    // A callback that makes too little room: nothing is written.
    for grow in [None, Some([place, place + 20])] {
        let full = with_callback(1, 4, grow);
        assert_eq!(full.call(INSTANCES, &[BUFFER, 9]), Ok(0));
        assert_eq!(full.calls.lock().expect("calls").len(), 1);
        assert_eq!(full.words(place, 2), [0, 0]);
    }
    assert_eq!(exact.call(INSTANCES, &[0, 3]), Ok(0), "no buffer");
}

#[test]
fn nops_leave_their_data_to_the_title() {
    let agc = agc(0x100, 0);
    agc.put(PACKETS + 4, &[0x1111, 0x2222]);
    agc.builds(NOP, &[3], &[0xc001_1000, 0x1111, 0x2222]);
    agc.builds(NOP, &[1], &[0xffff_1000]);
    agc.builds(NOP, &[2], &[0xc000_1000, 0]);
    let at = agc.position();
    for words in [0, 0x4002] {
        assert_eq!(agc.call(NOP, &[BUFFER, words]), Ok(0));
    }
    assert_eq!(agc.position(), at);
    assert_eq!(agc.call("t7PlZ9nt5Lc", &[7]), Ok(28), "its size");
}

#[test]
fn register_tables_are_built_and_patched() {
    let table = 0x12_3456_7890;
    let words = |opcode: u32| [0xc003_0000 | opcode << 8, 0x3456_7890, 0x12, 0x8000_0000, 5];
    let kinds = [
        ("ZvwO9euwYzc", "vcmNN+AAXnY", "d-6uF9sZDIU", 0x9f),
        ("-HOOCn0JY48", "Qrj4c+61z4A", "z2duB-hHQSM", 0x63),
        ("hvUfkUIQcOE", "6lNcCp+fxi4", "vRoArM9zaIk", 0x64),
    ];
    for (build, set_address, add, opcode) in kinds {
        let agc = agc(0x100, 0);
        let at = agc.builds(build, &[table, 5], &words(opcode));
        assert_eq!(agc.call(set_address, &[at, 0x77_0000_0104]), Ok(0));
        assert_eq!(agc.call(add, &[at, 3]), Ok(0));
        let patched = [words(opcode)[0], 0x104, 0x77, 0x8000_0000, 8];
        assert_eq!(agc.words(at, 5), patched);
        // Too many, a bad address, and another kind of packet.
        let error = agc.call(add, &[at, 0x3ff8]).expect_err("14 bits");
        assert!(error.detail.contains("8 + 16376"), "{error}");
        assert!(agc.call(set_address, &[at, 0x102]).is_err());
        assert_eq!(agc.words(at, 5), patched);
        let other = agc.builds(INSTANCES, &[1], &[0xc000_2f00, 1]);
        for patch in [set_address, add] {
            assert_eq!(agc.call(patch, &[other, 4]), Ok(0x8a6c_000c));
            assert_eq!(agc.call(patch, &[0, 4]), Ok(0x8a6c_000c));
        }
        assert_eq!(agc.words(other, 2), [0xc000_2f00, 1]);
        agc.refuses(build, &[table, 0x4000], "16384 registers");
        agc.refuses(build, &[0, 1], "1 registers at 0x0");
        agc.refuses(build, &[table + 2, 1], "1 registers");
    }
}

#[test]
fn a_run_of_shader_registers_is_copied_or_left_to_the_title() {
    const RANGE: &str = "n2fD4A+pb+g";
    let agc = agc(0x100, 0);
    let values = PACKETS + 0x300;
    agc.put(values, &[7, 8, 9]);
    let packet = [0xc003_7600, 0x8c, 7, 8, 9];
    agc.builds(RANGE, &[0x8c, values, 3], &packet);
    agc.put(agc.position() + 8, &[0xaaaa]);
    agc.builds(RANGE, &[0x240, 0, 1], &[0xc001_7600, 0x240, 0xaaaa]);
    agc.builds(RANGE, &[0x240, 0, 0], &[0xc000_7600, 0x240]);
    agc.refuses(RANGE, &[0xffff, 0, 2], "2 registers at 0xffff");
    agc.refuses(RANGE, &[0, 0, 0x3fff], "16383 registers");
    assert_eq!(agc.call("bxGoVxpdSPQ", &[3]), Ok(20), "its size");
}

#[test]
fn draws_and_their_state() {
    let agc = agc(0x100, 0);
    let indices = 0x12_3456_7892;
    agc.builds("l4fM9K-Lyks", &[indices], &[0xc001_2600, 0x3456_7892, 0x12]);
    agc.refuses("l4fM9K-Lyks", &[indices + 1], "indices at");
    let size = [0xc001_7a00, 0x2000_0243, 0x4000 | 0x400 | 0xc0 | 1];
    agc.builds("-KRzWekV120", &[1, 3, 1], &size);
    agc.refuses("-KRzWekV120", &[3, 0, 0], "index size 3");
    agc.refuses("-KRzWekV120", &[0, 0, 2], "object id 2");
    // Modifier bit 8 is the initiator's bit 5, unless bit 32 is set.
    let (bit, off) = (0x100, 0x1_0000_0100);
    agc.builds("Yw0jKSqop+E", &[4, 0], &[0xc001_2d00, 4, 2]);
    agc.builds("Yw0jKSqop+E", &[4, bit], &[0xc001_2d00, 4, 0x22]);
    agc.builds("Yw0jKSqop+E", &[4, off], &[0xc001_2d00, 4, 2]);
    let draw = [0xc003_3500, 6, 12, 6, 0x20];
    agc.builds("B+aG9DUnTKA", &[12, 6, bit], &draw);
    let none = [0xc003_3500, 1, 12, 0, 0];
    agc.builds("B+aG9DUnTKA", &[12, 0, off], &none);
}

#[test]
fn the_packets_around_a_frame() {
    let agc = agc(0x100, 0);
    agc.builds("TRO721eVt4g", &[0x3ff, 5], &[0xc000_1200, 5]);
    agc.refuses("TRO721eVt4g", &[0x1000, 0], "operation 0x1000");
    agc.refuses("TRO721eVt4g", &[0, 0x10], "state 0x10");
    // The subtypes are in header bits 2-7: 0x06 (a wait) and 0x17 (a flip).
    agc.builds("MWiElSNE8j8", &[1, 2], &[0xc002_1018, 1, 2, 0]);
    let argument = 0x1122_3344_5566_7788;
    let flip = [0xc004_105c, 1, 2, 3, 0x5566_7788, 0x1122_3344];
    agc.builds("YUeqkyT7mEQ", &[1, 2, 3, argument], &flip);
}

/// The first packet's `NOP` subtype is 0x1a, with the operation in its data.
#[test]
fn context_state_operations_keep_the_librarys_sizes() {
    let plain = |words: u32| 0xc000_1000 | (words - 2) << 16;
    let cases: [(u64, &[u32]); 4] = [
        (0, &[5]),
        (1, &[5, 8, 9, 3, 2]),
        (2, &[3, 5, 8, 9, 2]),
        (3, &[5, 8, 9, 3, 2, 5]),
    ];
    for (operation, sizes) in cases {
        let agc = agc(0x100, 0);
        let mut expected = Vec::new();
        for size in sizes {
            let start = expected.len();
            expected.resize(start + *size as usize, 0);
            expected[start] = plain(*size);
        }
        expected[0] |= 0x68;
        expected[1] = operation as u32;
        agc.builds(CONTEXT_STATE, &[operation], &expected);
    }
    let agc = agc(0x100, 0);
    agc.refuses(CONTEXT_STATE, &[4], "operation 4");
    // The state's 22 words are asked for together.
    let short = with_callback(21, 0, None);
    assert_eq!(short.call(CONTEXT_STATE, &[BUFFER, 1]), Ok(0));
    let calls = short.calls.lock().expect("calls").clone();
    assert_eq!(calls, [(CALLBACK, [BUFFER, 22, USER, 0])]);
    assert_eq!(short.position(), PACKETS);
}
