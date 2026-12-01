#![allow(clippy::expect_used)]

//! A submit lists what it was given and stops by name; it never succeeds. And the state that
//! joins two shader objects for a draw.

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{Agc, BUFFER, PACKETS, agc};

const DRIVER: &str = "libSceAgcDriver";
const SUBMIT: [&str; 2] = ["UglJIZjGssM", "AhGvpITrf4M"];
const DESCRIPTION: u64 = 0x1080;
const TABLE: u64 = PACKETS + 0x400;

fn submit(agc: &Agc, nid: &str, address: u64, words: u32) -> os::RegistryError {
    agc.put_wide(DESCRIPTION, address);
    agc.put(DESCRIPTION + 8, &[words]);
    let error = agc.call_in(DRIVER, nid, &[DESCRIPTION]);
    let error = error.expect_err("a submit never succeeds");
    assert_eq!(error.kind, "Unimplemented");
    error
}

#[test]
fn a_submit_lists_its_packets_in_order_and_stops() {
    let agc = agc(0x100, 0);
    let build = |nid: &str, arguments: &[u64]| {
        let mut all = vec![BUFFER];
        all.extend(arguments);
        assert_ne!(agc.call(nid, &all), Ok(0));
    };
    agc.put(TABLE, &[0x318, 0xabcd, 0x31c, 0x1234]);
    build("TRO721eVt4g", &[0, 0]);
    build("MWiElSNE8j8", &[1, 0]);
    build("ZvwO9euwYzc", &[TABLE, 2]);
    build("LtTouSCZjHM", &[1]);
    build("Yw0jKSqop+E", &[3, 0]);
    build("qj7QZpgr9Uw", &[0]);
    build("YUeqkyT7mEQ", &[1, 0, 1, 7]);
    let count = ((agc.position() - PACKETS) / 4) as u32;
    let expected = [
        "0x0000 0x12 CLEAR_STATE (2) c0001200 00000000",
        "0x0002 NOP subtype 0x06 wait until safe for rendering (4) c0021018 00000001",
        "0x0006 0x9f SET_CONTEXT_REG_INDIRECT (5) c0039f00",
        "         0x0318 = 0000abcd",
        "         0x031c = 00001234",
        "0x000b NOP subtype 0x00 plain (1) ffff1000",
        "0x000c 0x2d DRAW_INDEX_AUTO (3) c0012d00 00000003 00000002",
        "0x000f NOP subtype 0x1a context state (5)",
        "0x0014 NOP subtype 0x17 flip (6) c004105c 00000001 00000000 00000001 00000007",
    ];
    for nid in SUBMIT {
        let error = submit(&agc, nid, PACKETS, count);
        let lines: Vec<&str> = error.detail.lines().skip(1).collect();
        assert_eq!(lines.len(), expected.len(), "{error}");
        for (line, start) in lines.iter().zip(expected) {
            assert!(line.starts_with(start), "{line}");
        }
    }
}

/// What A4 does not know yet must be visible: unknown packets and subtypes are named, and a
/// list that cannot go on says so.
#[test]
fn unknown_and_broken_packets_are_visible() {
    let agc = agc(0x100, 0);
    let unknown = [0xc000_10fc, 1, 0xc000_7700, 2, 0x8000_0000];
    agc.put(PACKETS, &unknown);
    agc.put(
        PACKETS + 20,
        &[0xc003_6300, 0xffff_0000, 0xff, 0x8000_0000, 1],
    );
    agc.put(PACKETS + 40, &[0xc010_3700, 0, 0]);
    let error = submit(&agc, SUBMIT[0], PACKETS, 13);
    for line in [
        "0x0000 NOP subtype 0x3f unknown subtype (2)",
        "0x0002 0x77 unknown opcode (2)",
        "0x0004 filler (1)",
        "0x0005 0x63 SET_SH_REG_INDIRECT (5)",
        "         table not read:",
        "0x000a does not fit, so the list ends here: (1) c0103700",
    ] {
        assert!(error.detail.contains(line), "{line}: {error}");
    }
    agc.put(PACKETS, &[0x1234]);
    let error = submit(&agc, SUBMIT[0], PACKETS, 1);
    assert!(error.detail.contains("0x0000 does not fit"), "{error}");
    for (address, count) in [(0, 4), (PACKETS + 2, 4), (PACKETS, 0), (PACKETS, 0x10_0000)] {
        let error = submit(&agc, SUBMIT[0], address, count);
        assert!(error.detail.contains("words at"), "{error}");
    }
    let none = agc.call_in(DRIVER, SUBMIT[0], &[0]);
    assert_eq!(none, Ok(0x8002_0016));
}

const GEOMETRY: u64 = 0x1500;
const PIXEL: u64 = 0x1600;
const SPECIALS: u64 = 0x1700;
const SEMANTICS: u64 = 0x1800;
const OUT: u64 = 0x1900;

/// Created objects: a geometry stage (`stages` is its stages register) and a pixel stage.
fn objects(stages: u32, inputs: &[u32], outputs: &[u32]) -> Agc {
    let agc = agc(0x10, 0);
    agc.put_wide(GEOMETRY + 0x28, SPECIALS);
    agc.put_wide(GEOMETRY + 0x38, SEMANTICS);
    agc.put(GEOMETRY + 0x54, &[(outputs.len() as u32) << 16, 2 << 16]);
    agc.put(SPECIALS, &[0x25b, 5, 0x2d5, stages]);
    agc.put(SPECIALS + 0x20, &[0x29b, 9, 0x262, 3]);
    agc.put(SEMANTICS, outputs);
    agc.put_wide(PIXEL + 0x30, SEMANTICS + 0x80);
    agc.put(PIXEL + 0x50, &[inputs.len() as u32]);
    agc.put(SEMANTICS + 0x80, inputs);
    agc
}

#[test]
fn the_primitive_state_comes_from_the_geometry_stage() {
    const CREATE: &str = "D9sr1xGUriE";
    let create = |agc: &Agc, geometry, primitive| {
        agc.call(CREATE, &[OUT, OUT + 0x40, 0, geometry, primitive])
    };
    let agc = objects(0x2000, &[], &[]);
    for (primitive, output) in [(1, 0), (3, 1), (4, 2), (6, 2), (7, 3), (17, 4)] {
        assert_eq!(create(&agc, GEOMETRY, primitive), Ok(0));
        assert_eq!(agc.words(OUT, 4), [0x2d5, 0x2000, 0x29b, output]);
        let config = [0x25b, 5, 0x262, 3, 0x242, primitive as u32];
        assert_eq!(agc.words(OUT + 0x40, 6), config);
    }
    // With a geometry shader proper, its own output primitive is used.
    let proper = objects(0x2020, &[], &[]);
    assert_eq!(create(&proper, GEOMETRY, 4), Ok(0));
    assert_eq!(proper.words(OUT, 4), [0x2d5, 0x2020, 0x29b, 9]);
    assert_eq!(create(&agc, 0, 4), Ok(0x8002_0016));
    assert_eq!(create(&agc, PIXEL, 4), Ok(0x8002_0016));
    assert!(create(&agc, GEOMETRY, 8).is_err(), "unknown primitive");
    assert!(agc.call(CREATE, &[OUT, 0, PIXEL, GEOMETRY, 4]).is_err());
    assert_eq!(agc.call(CREATE, &[0, 0, 0, 0, 4]), Ok(0));
    agc.put(SPECIALS, &[0x25c]);
    let error = create(&agc, GEOMETRY, 4).expect_err("another register");
    assert!(error.detail.contains("special registers"), "{error}");
}

#[test]
fn pixel_inputs_find_the_outputs_with_their_semantics() {
    const CREATE: &str = "dbOlWdppb4o";
    // Found at location 3; flat; custom; not found, with default 2.
    let inputs = [0x0f, 0x0040_0010, 0x0100_0011, 0x2000_0012];
    let agc = objects(0, &inputs, &[0x0100, 0x030f, 0x0410, 0x0511]);
    let create = |geometry, pixel| agc.call(CREATE, &[OUT, geometry, pixel]);
    let table = |first: &[u32]| {
        let mut table: Vec<u32> = (0..32).flat_map(|index| [0x191 + index, index]).collect();
        for (index, value) in first.iter().enumerate() {
            table[index * 2 + 1] = *value;
        }
        table
    };
    assert_eq!(create(GEOMETRY, PIXEL), Ok(0));
    let values = [3, 0x400 | 4, 0x400 | 0x20 | 5, 0x200 | 0x20];
    assert_eq!(agc.words(OUT, 64), table(&values));
    assert_eq!(create(GEOMETRY, 0), Ok(0), "no pixel stage");
    assert_eq!(agc.words(OUT, 64), table(&[]));
    assert_eq!(create(0, PIXEL), Ok(0x8002_0016));
    assert_eq!(agc.call(CREATE, &[0, GEOMETRY, PIXEL]), Ok(0x8002_0016));
    agc.put(SEMANTICS + 0x80, &[0x0010_000f]);
    let error = create(GEOMETRY, PIXEL).expect_err("half float");
    assert!(error.detail.contains("half-float input 0x0010000f"));
}
