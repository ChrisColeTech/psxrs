//! The wrapper over a host that answers each access unit with its picture at once (decode
//! order, as VideoToolbox does): what the title gets back from each decode and flush.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::writer::{Params, access_unit};
use crate::RegistryError;
use crate::videodec::{Picture, VideoDecoder, in_display_order};

const MOVIE: Params = Params {
    poc_type: 0,
    reorder: Some(2),
    scaling_list: false,
};
const FRAME: usize = 64;

/// Decode order: writes the unit's last byte (a counter the test appends) over the frame.
#[derive(Default)]
struct Host {
    resets: Arc<AtomicUsize>,
}

impl VideoDecoder for Host {
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError> {
        frame.fill(au.last().copied().unwrap_or(0));
        Ok(Some(Picture {
            width: 8,
            height: 4,
            pitch: 8,
            padded_height: 4,
            pts: pts.wrapping_add(1000),
            attached,
        }))
    }

    fn flush(&mut self, _frame: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        Ok(None)
    }

    fn reset(&mut self) {
        self.resets.fetch_add(1, Ordering::SeqCst);
    }
}

/// One access unit: (IDR, reference, frame_num, POC lsb or delta, the title's pts).
type Unit = (bool, bool, u32, u32, u64);

/// What each call hands back: `Some((pts, attached, the frame's byte))` or `None`, for each
/// unit in order and then flushes until one gives nothing.
fn run(params: Params, units: &[Unit]) -> Vec<Option<(u64, u64, u8)>> {
    let mut decoder = in_display_order(Box::new(Host::default()));
    let mut out = Vec::new();
    let mut frame = vec![0u8; FRAME];
    for (index, &(idr, reference, num, count, pts)) in units.iter().enumerate() {
        let mut au = access_unit(params, idr, reference, num, count);
        // A trailing SEI-like unit carries the marker byte the host copies.
        au.extend([0, 0, 1, 0x06, index as u8 + 1]);
        let picture = decoder
            .decode(&au, pts, 0x5000 + pts, &mut frame)
            .expect("decode");
        out.push(picture.map(|picture| (picture.pts, picture.attached, frame[0])));
    }
    loop {
        let picture = decoder.flush(&mut frame).expect("flush");
        out.push(picture.map(|picture| (picture.pts, picture.attached, frame[0])));
        if picture.is_none() {
            return out;
        }
    }
}

fn pts_of(out: &[Option<(u64, u64, u8)>]) -> Vec<Option<u64>> {
    out.iter()
        .map(|picture| picture.map(|(pts, _, _)| pts))
        .collect()
}

/// I0 P3 B1 B2 P6 B4 B5 in decode order (POC = 2 x display index, pts = display index).
const GOP: [Unit; 7] = [
    (true, true, 0, 0, 0),
    (false, true, 1, 6, 3),
    (false, false, 2, 2, 1),
    (false, false, 2, 4, 2),
    (false, true, 2, 12, 6),
    (false, false, 3, 8, 4),
    (false, false, 3, 10, 5),
];

#[test]
fn b_frames_come_out_in_display_order_after_the_reorder_depth() {
    let out = run(MOVIE, &GOP);
    let expected = [
        None,
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        None,
    ];
    assert_eq!(pts_of(&out), expected);
}

#[test]
fn each_picture_keeps_its_own_units_pts_attached_value_and_pixels() {
    let out = run(MOVIE, &GOP);
    // Display index 3 was the second unit decoded: its marker byte is 2.
    assert_eq!(out[5], Some((3, 0x5003, 2)));
    assert_eq!(out[2], Some((0, 0x5000, 1)));
    assert_eq!(out[8], Some((6, 0x5006, 5)));
}

#[test]
fn an_idr_shows_every_earlier_picture_first() {
    let mut units = GOP.to_vec();
    units.extend([
        (true, true, 0, 0, 7),
        (false, true, 1, 4, 9),
        (false, false, 2, 2, 8),
    ]);
    let shown: Vec<u64> = pts_of(&run(MOVIE, &units)).into_iter().flatten().collect();
    assert_eq!(shown, (0..10).collect::<Vec<_>>());
}

#[test]
fn the_poc_lsb_wraps_without_reordering_the_pictures_across_it() {
    // LOG2_POC_LSB 6 (lsb below 64): P frames at 20, 40, 60, then lsb 4 (= 68), then
    // B frames at lsb 62, 0 and 2 (= 62, 64, 66) between the last two.
    let units = [
        (true, true, 0, 0, 0),
        (false, true, 1, 20, 10),
        (false, true, 2, 40, 20),
        (false, true, 3, 60, 30),
        (false, true, 4, 4, 34),
        (false, false, 5, 62, 31),
        (false, false, 5, 0, 32),
        (false, false, 5, 2, 33),
    ];
    let shown: Vec<u64> = pts_of(&run(MOVIE, &units)).into_iter().flatten().collect();
    assert_eq!(shown, [0, 10, 20, 30, 31, 32, 33, 34]);
}

#[test]
fn poc_type_2_streams_are_shown_as_decoded_with_no_delay() {
    let params = Params {
        poc_type: 2,
        reorder: None,
        ..MOVIE
    };
    let units = [
        (true, true, 0, 0, 0),
        (false, true, 1, 0, 1),
        (false, false, 2, 0, 2),
    ];
    assert_eq!(
        pts_of(&run(params, &units)),
        [Some(0), Some(1), Some(2), None]
    );
}

#[test]
fn poc_type_1_counts_follow_frame_num() {
    let params = Params {
        poc_type: 1,
        reorder: Some(1),
        ..MOVIE
    };
    // The SPS's cycle is [2] with -1 for a non-reference picture: I counts 0, the P after it
    // (frame_num 1) 2, the b after that (frame_num 2, non-reference) 2 - 1 = 1.
    let units = [
        (true, true, 0, 0, 0),
        (false, true, 1, 0, 2),
        (false, false, 2, 0, 1),
    ];
    let shown: Vec<u64> = pts_of(&run(params, &units)).into_iter().flatten().collect();
    assert_eq!(shown, [0, 1, 2]);
}

#[test]
fn a_unit_whose_parameter_sets_are_unknown_is_shown_in_decode_order() {
    let mut decoder = in_display_order(Box::new(Host::default()));
    let mut frame = vec![0u8; FRAME];
    let slice = super::writer::slice(MOVIE, false, true, 1, 6);
    let picture = decoder.decode(&slice, 11, 12, &mut frame).expect("decode");
    assert_eq!(
        picture.map(|picture| (picture.pts, picture.attached)),
        Some((11, 12))
    );
}

#[test]
fn reset_drops_the_waiting_pictures_and_resets_the_host() {
    let host = Host::default();
    let resets = Arc::clone(&host.resets);
    let mut decoder = in_display_order(Box::new(host));
    let mut frame = vec![0u8; FRAME];
    for &(idr, reference, num, count, pts) in &GOP[..2] {
        let au = access_unit(MOVIE, idr, reference, num, count);
        assert_eq!(
            decoder.decode(&au, pts, 0, &mut frame).expect("decode"),
            None
        );
    }
    decoder.reset();
    assert_eq!(resets.load(Ordering::SeqCst), 1);
    assert_eq!(decoder.flush(&mut frame).expect("flush"), None);
}
