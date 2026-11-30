#![allow(clippy::expect_used)]

mod support;

use loader::formats::eh_ranges::{EhRanges, ranges};

#[test]
fn the_eh_header_points_at_records_ending_at_the_terminator() {
    let data = support::eh_elf();
    let image = loader::formats::parse("eh.elf", &data).expect("parse");
    let found = ranges(&image, &data).expect("ranges");
    assert_eq!(
        found,
        Some(EhRanges {
            header_address: 0x30a0,
            header_size: 20,
            frame_address: 0x3000,
            // CIE (4 + 15) + FDE (4 + 17) + zero terminator (4)
            frame_size: 0x2c,
        })
    );
}

#[test]
fn a_module_without_an_eh_header_has_no_ranges() {
    let data = support::elf(0xfe10, &[0xc3], false);
    let image = loader::formats::parse("plain.elf", &data).expect("parse");
    assert_eq!(ranges(&image, &data).expect("ranges"), None);
}
