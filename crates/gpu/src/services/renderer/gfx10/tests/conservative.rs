#![allow(clippy::expect_used)]

//! `PA_SC_CONSERVATIVE_RASTERIZATION_CNTL` (`conservative.rs`): GTA VI's `0x6001` (p26diag)
//! overestimates; the reset value leaves it off; any other value is refused by name. With no
//! device.

use super::super::build::scene::words::*;
use super::super::build::scene::{and, build, colored, refused};

#[test]
fn the_over_rasterize_value_reaches_the_request_and_the_reset_value_does_not() {
    let with = |value: u32| and(colored(), context(0x313, &[value]));
    for (value, wanted) in [
        (0x6001, true),
        (0x6000, false),
        (0, false),
        (0x1f6000, false),
    ] {
        let made = build(&with(value)).expect("built").expect("pixels");
        assert_eq!(made.request.raster.conservative, wanted, "{value:#x}");
    }
    assert!(
        !build(&colored())
            .expect("built")
            .expect("pixels")
            .request
            .raster
            .conservative
    );
    for value in [0x6003, 0x6005, 0x1, 0x7001] {
        refused(&with(value), &["0x313", &format!("{value:#x}")]);
    }
}
