#![allow(clippy::expect_used)]

//! Fused shaders (`sceAgcGetFusedShaderSize_0080`, `sceAgcFuseShaderHalves_0200`), the
//! tessellation ring and off-chip parameters, and the debug exception. The expected values
//! follow rps5e `agc/tests.rs:2210-2246` and AnyPS5 `Misc/src/ShaderFusion.cpp`.

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{Agc, agc};

const SIZE: &str = "dolOmWH+huQ";
const FUSE: &str = "fd5Bp5tGTgo";
const SET_RING: &str = "XlNp7jzGiPo";
const GET_RING: &str = "e-YMQ+2tj9M";
const OFF_CHIP: &str = "MM4IZSEYytQ";
const RAISE: &str = "T6xuVw0KUJo";
const DRIVER: &str = "libSceAgcDriver";
const INVALID_HALVES: u64 = 0x8a6c_0008;

const FRONT: u64 = 0x1400;
const BACK: u64 = 0x1480;
const FUSED: u64 = 0x1500;
const SCRATCH: u64 = 0x1580;
const FRONT_CODE: u64 = 0x0112_3456_7800;
const BACK_CODE: u64 = 0x0066_0000_0000;

/// A created shader half: its stage, code, registers and the wave-32 bits of its stages.
fn half(agc: &Agc, object: u64, stage: u32, code: u64, registers: &[[u32; 2]], stages: u32) {
    let (table, specials) = (object + 0x200, object + 0x300);
    agc.put_wide(object + 0x10, code);
    agc.put_wide(object + 0x20, table);
    agc.put_wide(object + 0x28, specials);
    agc.put(object + 0x58, &[stage << 16, registers.len() as u32]);
    agc.put(table, registers.as_flattened());
    agc.put(specials + 0x0c, &[stages]);
}

fn geometry(agc: &Agc, front_stages: u32) {
    let front = [[0x80, 0xf00d], [0x8a, 3], [0x8b, 0x0800_0004]];
    half(agc, FRONT, 4, FRONT_CODE, &front, front_stages);
    let back = [
        [0x80, 0],
        [0x88, (BACK_CODE >> 8) as u32],
        [0x89, 0],
        [0x8a, 7],
        [0x8b, 0x1000_0000],
        [0xc8, 0],
        [0xc9, 0x155],
    ];
    half(agc, BACK, 6, BACK_CODE, &back, 0);
}

#[test]
fn geometry_halves_fuse_into_the_scratch_registers() {
    let agc = agc(0x10, 0);
    geometry(&agc, 0);
    let out = FUSED + 0x200;
    assert_eq!(agc.call(SIZE, &[out, FRONT, BACK]), Ok(0));
    assert_eq!(agc.words(out, 3), [56, 0, 4]);
    assert_eq!(agc.call(FUSE, &[FUSED, FRONT, BACK, SCRATCH]), Ok(0));
    assert_eq!(agc.words(FUSED + 0x58, 1)[0] >> 16 & 0xff, 2, "geometry");
    assert_eq!(agc.words(FUSED + 0x20, 2), [SCRATCH as u32, 0]);
    assert_eq!(agc.words(FUSED + 0x08, 2), [0, 0], "no user data");
    assert_eq!(agc.words(FUSED + 0x10, 2), [0, 0x66], "the back's code");
    let expected = [
        [0x80, 0xf00d],
        [0x88, (BACK_CODE >> 8) as u32],
        [0x89, 0],
        [0x8a, 7],
        [0x8b, 0x0800_0004],
        [0xc8, 0x1234_5678],
        [0xc9, 0x101],
    ];
    assert_eq!(agc.words(SCRATCH, 14), expected.as_flattened());
    assert_eq!(
        agc.words(BACK + 0x200, 2),
        [0x80, 0],
        "the back is unchanged"
    );
}

#[test]
fn halves_that_do_not_pair_are_refused() {
    let agc = agc(0x10, 0);
    geometry(&agc, 1 << 22);
    let halves = agc.call(FUSE, &[FUSED, FRONT, BACK, SCRATCH]);
    assert_eq!(halves, Ok(INVALID_HALVES), "wave sizes differ");
    assert_eq!(
        agc.call(FUSE, &[FUSED, BACK, FRONT, SCRATCH]),
        Ok(INVALID_HALVES)
    );
    assert_eq!(agc.call(SIZE, &[FUSED, BACK, BACK]), Ok(INVALID_HALVES));
    assert_eq!(agc.call(FUSE, &[0, FRONT, BACK, SCRATCH]), Ok(0x8002_0016));
    geometry(&agc, 0);
    let error = agc
        .call(FUSE, &[FUSED, FRONT, BACK, 0])
        .expect_err("scratch");
    assert!(error.to_string().contains("no memory"), "{error}");
}

#[test]
fn hull_halves_need_their_checksums() {
    let agc = agc(0x10, 0);
    let front = [
        [0x100, 0xaa],
        [0x100, 0xbb],
        [0x10a, 0x1000_0001],
        [0x10b, 2],
    ];
    half(&agc, FRONT, 5, FRONT_CODE, &front, 0);
    let back = [
        [0x100, 0],
        [0x100, 0],
        [0x10a, 0x2000_0000],
        [0x10b, 0],
        [0x148, 0],
        [0x149, 0],
    ];
    half(&agc, BACK, 7, BACK_CODE, &back, 0);
    assert_eq!(agc.call(FUSE, &[FUSED, FRONT, BACK, SCRATCH]), Ok(0));
    let expected = [
        [0x100, 0xaa],
        [0x100, 0xbb],
        [0x10a, 0x2000_0001],
        [0x10b, 2],
        [0x148, 0x1234_5678],
        [0x149, 1],
    ];
    assert_eq!(agc.words(SCRATCH, 12), expected.as_flattened());
    assert_eq!(agc.words(FUSED + 0x58, 1)[0] >> 16 & 0xff, 3, "hull");
    agc.put(BACK + 0x200, &[0x101]);
    let error = agc
        .call(FUSE, &[FUSED, FRONT, BACK, SCRATCH])
        .expect_err("checksum");
    assert!(error.to_string().contains("checksum"), "{error}");
}

#[test]
fn the_ring_and_off_chip_parameters_are_kept() {
    let agc = agc(0x10, 0);
    let (base, size) = (FUSED, FUSED + 8);
    assert_eq!(agc.call_in(DRIVER, GET_RING, &[base, size]), Ok(0));
    assert_eq!(agc.words(base, 3), [0xf000_0000, 0xf, 0x2_0000]);
    assert_eq!(agc.call_in(DRIVER, SET_RING, &[0, 8]), Ok(0x8002_0016));
    assert_eq!(
        agc.call_in(DRIVER, SET_RING, &[0x7_0000_0000, 0x4000]),
        Ok(0)
    );
    assert_eq!(agc.call_in(DRIVER, GET_RING, &[base, size]), Ok(0));
    assert_eq!(agc.words(base, 3), [0, 7, 0x4000]);
    assert_eq!(agc.call_in(DRIVER, OFF_CHIP, &[1, 2, 3]), Ok(0));
    let now = os::tessellation();
    assert_eq!((now.ring_base, now.ring_size), (0x7_0000_0000, 0x4000));
    assert_eq!(now.off_chip, [1, 2, 3]);
    assert_eq!(agc.call(RAISE, &[0x1234_abcd]), Ok(0), "the caller goes on");
}
