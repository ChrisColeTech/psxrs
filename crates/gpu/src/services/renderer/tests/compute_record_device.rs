use super::{every_of, fitted, read_blobs, write_blobs};

#[test]
fn every_takes_numbers_above_one_only() {
    assert_eq!(every_of("30".into()), Some(30));
    assert_eq!(every_of("1".into()), None);
    assert_eq!(every_of("on".into()), None);
}

#[test]
fn fitted_rows_land_at_the_levels_pitch_and_the_rest_is_zero() {
    // 2 x 2 texels of one byte into a 3 x 3 level.
    let out = fitted(&[1, 2, 3, 4], (2, 2), (3, 3), 1);
    assert_eq!(out, vec![1, 2, 0, 3, 4, 0, 0, 0, 0]);
}

#[test]
fn a_padded_targets_rows_give_the_level_its_top_left() {
    // 4 x 3 texels of one byte (a target wider and taller than its T#) into a 2 x 2 level.
    let texels: Vec<u8> = (1..=12).collect();
    assert_eq!(fitted(&texels, (4, 3), (2, 2), 1), vec![1, 2, 5, 6]);
}

#[test]
fn a_surface_over_two_blobs_is_read_and_written_where_each_holds_it() {
    let mut blobs = vec![(0x100, vec![1u8; 4]), (0x108, vec![2u8; 4])];
    let mut out = vec![9u8; 12];
    read_blobs(&blobs, 0x100, &mut out);
    // The gap between the blobs keeps what the buffer held.
    assert_eq!(out, vec![1, 1, 1, 1, 9, 9, 9, 9, 2, 2, 2, 2]);
    let written = write_blobs(&mut blobs, 0x102, &[7; 8]);
    // Two bytes land in each blob; the four in the gap land nowhere.
    assert_eq!(written, 4);
    assert_eq!(blobs[0].1, vec![1, 1, 7, 7]);
    assert_eq!(blobs[1].1, vec![7, 7, 2, 2]);
}
