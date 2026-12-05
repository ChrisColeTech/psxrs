#![allow(clippy::expect_used)]

//! Stalling the parser, and turning written packets into `NOP`s. The expected words are written
//! out from the references' layouts.

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{PACKETS, agc};

const STALL: &str = "u2T2DiA5hRI";
const SET_NOP: &str = "K2mciNVxUCE";

#[test]
fn the_parser_stall_is_two_words() {
    let agc = agc(0x100, 0);
    agc.builds(STALL, &[], &[0xc000_4200, 0]);
}

#[test]
fn a_packet_becomes_a_nop_of_its_length() {
    let agc = agc(0x100, 0);
    let (release, marker, one) = (PACKETS + 0x40, PACKETS + 0x80, PACKETS + 0xc0);
    // a release with a flag byte, a marker NOP, a one-word NOP
    agc.put(release, &[0xc006_4904, 1, 2]);
    agc.put(marker, &[0xc002_1000, 0x6875_0007, 9]);
    agc.put(one, &[0xffff_1000]);
    for at in [release, marker, one] {
        assert_eq!(agc.call(SET_NOP, &[at]), Ok(0));
    }
    assert_eq!(agc.words(release, 3), [0xc006_1000, 1, 2]);
    assert_eq!(
        agc.words(marker, 3),
        [0xc002_1000, 7, 9],
        "no longer a marker"
    );
    assert_eq!(agc.words(one, 1), [0xffff_1000]);
    assert_eq!(agc.call(SET_NOP, &[0]), Ok(0x8002_0016));
}
