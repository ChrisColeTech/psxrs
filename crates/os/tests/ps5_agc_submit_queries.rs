#![allow(clippy::expect_used)]

//! The state that joins two shader objects for a draw. (The submit calls are in
//! `ps5_agc_queue_queries.rs`, and the packet list that is saved for a developer is tested beside
//! its code.)

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{Agc, agc};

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
    // Half-float inputs (rps5e and AnyPS5 agree): the low half, an output that writes
    // neither half (both use their defaults); both halves, an output writing both, high
    // default 3; the high half only, not found, default 2 for both halves.
    agc.put(SEMANTICS, &[0x0100, 0x030f, 0x0030_0410]);
    agc.put(SEMANTICS + 0x80, &[0x0010_000f, 0xc030_0010, 0x8020_0012]);
    assert_eq!(create(GEOMETRY, PIXEL), Ok(0));
    let values = [0x0118_0023, 0x0368_0004, 0x0248_0220, 0x200 | 0x20];
    assert_eq!(agc.words(OUT, 64), table(&values));
}
