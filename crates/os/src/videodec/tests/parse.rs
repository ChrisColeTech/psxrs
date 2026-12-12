use super::writer::{LOG2_FRAME_NUM, LOG2_POC_LSB, Params, Writer, access_unit, sps};
use crate::videodec::bits::{Bits, nal_units};
use crate::videodec::h264;

const MOVIE: Params = Params {
    poc_type: 0,
    reorder: Some(2),
    scaling_list: false,
};

#[test]
fn exp_golomb_fields_read_back_through_emulation_prevention() {
    let mut w = Writer::default();
    w.ue(0)
        .ue(7)
        .se(-3)
        .se(4)
        .u(24, 0)
        .u(8, 1)
        .u(32, 0xdead_beef)
        .ue(70_000);
    let unit = w.nal(0x01);
    assert!(
        unit.windows(3).any(|run| run == [0, 0, 3]),
        "a 00 00 03 was written"
    );
    let mut bits = Bits::new(&unit[5..], 64);
    assert_eq!(bits.ue(), Some(0));
    assert_eq!(bits.ue(), Some(7));
    assert_eq!(bits.se(), Some(-3));
    assert_eq!(bits.se(), Some(4));
    assert_eq!(bits.u(24), Some(0));
    assert_eq!(bits.u(8), Some(1));
    assert_eq!(bits.u(32), Some(0xdead_beef));
    assert_eq!(bits.ue(), Some(70_000));
}

#[test]
fn a_read_past_the_end_is_none() {
    let mut bits = Bits::new(&[0x80], 64);
    assert_eq!(bits.u(1), Some(1));
    assert_eq!(bits.u(8), None);
    assert_eq!(Bits::new(&[0, 0], 64).ue(), None);
}

#[test]
fn an_access_unit_splits_into_its_units_at_three_and_four_byte_start_codes() {
    let mut au = access_unit(MOVIE, true, true, 0, 0);
    au.extend([0, 0, 1, 0x06, 0x05, 0x80]);
    let units = nal_units(&au);
    let headers: Vec<u8> = units.iter().map(|unit| unit[0]).collect();
    assert_eq!(headers, [0x67, 0x68, 0x65, 0x06]);
    assert_eq!(units[3], [0x06, 0x05, 0x80]);
}

#[test]
fn the_movies_sps_gives_the_vui_reorder_depth_and_poc_fields() {
    let unit = sps(MOVIE);
    let (id, parsed) = h264::sps(&unit[5..]).expect("sps");
    assert_eq!(id, 0);
    assert_eq!(parsed.log2_max_frame_num, LOG2_FRAME_NUM);
    assert_eq!(parsed.poc_type, 0);
    assert_eq!(parsed.log2_max_poc_lsb, LOG2_POC_LSB);
    assert!(parsed.frame_mbs_only);
    assert_eq!(parsed.reorder, 2);
}

#[test]
fn a_scaling_list_is_skipped_to_the_fields_after_it() {
    let unit = sps(Params {
        scaling_list: true,
        reorder: Some(3),
        ..MOVIE
    });
    let (_, parsed) = h264::sps(&unit[5..]).expect("sps");
    assert_eq!(parsed.log2_max_poc_lsb, LOG2_POC_LSB);
    assert_eq!(parsed.reorder, 3);
}

#[test]
fn without_a_vui_the_depth_is_the_levels_dpb_or_none_for_poc_type_2() {
    let plain = Params {
        reorder: None,
        ..MOVIE
    };
    let (_, parsed) = h264::sps(&sps(plain)[5..]).expect("sps");
    // Level 4.2: MaxDpbMbs 34816 over 120x68 macroblocks.
    assert_eq!(parsed.reorder, 34816 / (120 * 68));
    let in_order = Params {
        poc_type: 2,
        ..plain
    };
    assert_eq!(h264::sps(&sps(in_order)[5..]).expect("sps").1.reorder, 0);
}

#[test]
fn a_slice_header_gives_its_frame_number_and_poc_lsb() {
    let unit = super::writer::slice(MOVIE, false, false, 9, 37);
    let (_, parsed) = h264::sps(&sps(MOVIE)[5..]).expect("sps");
    assert_eq!(h264::slice_pps(&unit[5..]), Some(0));
    let slice = h264::slice(unit[4], &unit[5..], &parsed).expect("slice");
    assert!(!slice.idr && !slice.reference);
    assert_eq!((slice.frame_num, slice.poc_lsb), (9, 37));
}
