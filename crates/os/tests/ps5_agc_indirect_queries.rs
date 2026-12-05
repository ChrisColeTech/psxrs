#![allow(clippy::expect_used)]

//! Draws and dispatches with their arguments in memory, the index count and address, direct
//! register writes, and the acquire's engine and release's data patches. The expected words
//! are written out from the references' layouts (rps5e `agc/builders.rs`, `agc/patch.rs`).

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{PACKETS, agc};

const INDEX_COUNT: &str = "8N2tmT3jmC8";
const DRAW_INDEX: &str = "q88lQ+GP5Yk";
const DRAW_INDIRECT: &str = "1q1titRBL6o";
const DRAW_INDEX_INDIRECT: &str = "t1vNu082-jM";
const SET_BASE: &str = "RmaJwLtc8rY";
const DISPATCH: &str = "k3GhuSNmBLU";
const DCB_DISPATCH_INDIRECT: &str = "CtB+A9-VxO0";
const ACB_DISPATCH_INDIRECT: &str = "j3EtxFkSIhQ";
const CONTEXT_DIRECT: &str = "LHFXRrlTPD8";
const USER_CONFIG_DIRECT: &str = "w4-d0n60hdo";
const SHADER_LIST: &str = "UZbQjYAwwXM";
const ENGINE: &str = "W0WEyog0f74";
const RELEASE_DATA: &str = "MlEw1feXcjg";
const INVALID_PACKET: u64 = 0x8a6c_000c;

#[test]
fn indexed_draws_and_their_count() {
    let agc = agc(0x100, 0);
    agc.builds(INDEX_COUNT, &[0], &[0xc000_1300, 1]);
    agc.builds(INDEX_COUNT, &[30], &[0xc000_1300, 30]);
    let indices = 0x1_2345_6780;
    let words = [0xc004_2700, 3, 0x2345_6780, 1, 3, 0x20];
    agc.builds(DRAW_INDEX, &[3, indices, 0x100], &words);
    let words = [0xc004_2700, 1, 0x2345_6780, 1, 0, 0];
    agc.builds(DRAW_INDEX, &[0, indices, 1 << 32 | 0x100], &words);
    let at = agc.position();
    assert_eq!(
        agc.call(DRAW_INDEX, &[agc_fixture::BUFFER, 3, indices + 1, 0]),
        Ok(0)
    );
    assert_eq!(agc.position(), at, "an odd address writes nothing");
}

#[test]
fn indirect_draws_name_their_registers() {
    let agc = agc(0x100, 0);
    agc.builds(
        DRAW_INDIRECT,
        &[0x20, 0x205],
        &[0xc003_2400, 0x20, 0x8d, 0x8c, 2],
    );
    let words = [0xc003_2500, 0x20, 0x008c_008d, 0x1000_008c, 0];
    agc.builds(DRAW_INDEX_INDIRECT, &[0x20, 0x207], &words);
    let words = [0xc003_2400, 0, 0x10c, 0x280, 2];
    agc.builds(DRAW_INDIRECT, &[0, 0x6000_0001], &words);
    let words = [0xc002_1102, 1, 0x1008, 3];
    agc.builds(SET_BASE, &[1, 0x3_0000_100f], &words);
    agc.builds(SET_BASE, &[0, 0x40], &[0xc002_1100, 1, 0x40, 0]);
}

#[test]
fn dispatches() {
    let agc = agc(0x100, 0);
    agc.builds(
        DISPATCH,
        &[4, 2, 1, 0xffff],
        &[0xc003_1500, 4, 2, 1, 0xa079],
    );
    agc.builds(
        DCB_DISPATCH_INDIRECT,
        &[0x40, 0],
        &[0xc001_1600, 0x40, 0x41],
    );
    let words = [0xc002_1600, 0x10, 5, 0x41];
    agc.builds(ACB_DISPATCH_INDIRECT, &[0x5_0000_0010, 1], &words);
}

#[test]
fn registers_written_directly() {
    let agc = agc(0x100, 0);
    let pair = 0xabcd << 32 | 0x1_0005;
    agc.builds(CONTEXT_DIRECT, &[pair], &[0xc001_6900, 5, 0xabcd]);
    agc.builds(USER_CONFIG_DIRECT, &[pair], &[0xc001_7900, 5, 0xabcd]);
    let list = PACKETS + 0x300;
    agc.put(list, &[0x10, 1, 0x11, 2, 0x20, 3]);
    let start = agc.position();
    let words = [0xc002_7600, 0x10, 1, 2, 0xc001_7600, 0x20, 3];
    agc.builds(SHADER_LIST, &[list, 3], &words);
    assert_eq!(
        agc.call(SHADER_LIST, &[agc_fixture::BUFFER, list, 0]),
        Ok(start + 28)
    );
    assert_eq!(agc.position(), start + 28, "no pairs, no packet");
}

#[test]
fn the_engine_and_release_data_patches() {
    let agc = agc(0x100, 0);
    let (acquire, release, other) = (PACKETS + 0x200, PACKETS + 0x240, PACKETS + 0x280);
    agc.put(acquire, &[0xc006_5800, 0x1234]);
    assert_eq!(agc.call(ENGINE, &[acquire, 1]), Ok(0));
    assert_eq!(agc.words(acquire + 4, 1), [0x8000_1234]);
    assert_eq!(agc.call(ENGINE, &[acquire, 0x102]), Ok(0));
    assert_eq!(agc.words(acquire + 4, 1), [0x1234]);
    agc.put(other, &[0xc000_4200, 0]);
    assert_eq!(agc.call(ENGINE, &[other, 1]), Ok(INVALID_PACKET));
    agc.put(release, &[0xc006_4900, 0x514, 0x4000_0000, 0, 0, 0, 0, 0]);
    assert_eq!(
        agc.call(RELEASE_DATA, &[release, 0x1122_3344_5566_7788]),
        Ok(0)
    );
    assert_eq!(agc.words(release + 20, 2), [0x5566_7788, 0x1122_3344]);
    agc.put(release + 8, &[0x0400_0000]);
    assert_eq!(agc.call(RELEASE_DATA, &[release, 9]), Ok(0));
    assert_eq!(
        agc.words(release + 20, 2),
        [0x5566_7788, 0x1122_3344],
        "interrupt only"
    );
    assert_eq!(agc.call(RELEASE_DATA, &[other, 9]), Ok(INVALID_PACKET));
}
