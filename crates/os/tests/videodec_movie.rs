//! Opt-in (`PSXRS_DUMP_PS4_FOLDER` = First Light's CUSA00575 folder): the story cutscene's
//! first seconds through this machine's decoder, alone and behind the display order. On macOS
//! the host answers each access unit with that unit's picture (decode order); behind the
//! wrapper the pictures come in display order, which the pictures themselves show: neighbours
//! on screen differ less than neighbours in decode order (docs/waves/MOV-FL.md). On Windows
//! the host already gives the display order, the same one the wrapper works out from the
//! slice headers (docs/waves/FLWIN-MOVIE.md).
#![allow(clippy::expect_used)]

use std::time::Instant;

use os::{VideoDecoder, in_display_order, videodec_host};

const MOVIE: &str = "art/movies/cutscene/v_int_therapy.bsf";
const READ_BYTES: usize = 12 << 20;
const UNITS: usize = 120;
const FRAME_BYTES: usize = 2048 * 1088 * 3 / 2;
const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;

/// The stream's access units: a new one at each parameter set or SEI after a slice, and at
/// each slice whose `first_mb_in_slice` is 0 after a slice.
fn access_units(bytes: &[u8], wanted: usize) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at + 4 <= bytes.len() {
        if bytes[at..at + 3] == [0, 0, 1] {
            starts.push(at);
            at += 3;
        } else {
            at += 1;
        }
    }
    let (mut units, mut begin, mut sliced) = (Vec::new(), 0, false);
    for &start in &starts {
        let kind = bytes[start + 3] & 0x1f;
        let first = matches!(kind, 1 | 5) && bytes[start + 4] & 0x80 != 0;
        let boundary = sliced && (matches!(kind, 6..=9) || first);
        if boundary {
            let end = if start > 0 && bytes[start - 1] == 0 {
                start - 1
            } else {
                start
            };
            units.push(&bytes[begin..end]);
            if units.len() == wanted {
                return units;
            }
            (begin, sliced) = (end, false);
        }
        sliced |= matches!(kind, 1 | 5);
    }
    units
}

/// Mean absolute luma difference between two pictures, over a sparse grid.
fn difference(a: &[u8], b: &[u8]) -> f64 {
    let (mut sum, mut count) = (0u64, 0u64);
    for y in (0..HEIGHT).step_by(8) {
        for x in (0..WIDTH).step_by(8) {
            let at = y * WIDTH + x;
            sum += u64::from(a[at].abs_diff(b[at]));
            count += 1;
        }
    }
    sum as f64 / count as f64
}

/// Every unit, then flushes: the pts of each picture handed out (pts = decode index), the mean
/// neighbour difference, and the decode times in microseconds.
fn play(decoder: &mut dyn VideoDecoder, units: &[&[u8]]) -> (Vec<u64>, f64, Vec<u128>) {
    let mut frame = vec![0u8; FRAME_BYTES];
    let (mut shown, mut previous, mut diffs, mut costs) = (Vec::new(), None, Vec::new(), vec![]);
    let mut keep = |picture: Option<os::Picture>, frame: &[u8], shown: &mut Vec<u64>| {
        let Some(picture) = picture else { return false };
        assert_eq!(picture.pitch as usize, WIDTH);
        shown.push(picture.pts);
        let luma = frame[..WIDTH * HEIGHT].to_vec();
        if let Some(last) = previous.replace(luma) {
            diffs.push(difference(&last, previous.as_ref().expect("luma")));
        }
        true
    };
    for (index, unit) in units.iter().enumerate() {
        let began = Instant::now();
        let picture = decoder.decode(unit, index as u64, index as u64, &mut frame);
        costs.push(began.elapsed().as_micros());
        keep(picture.expect("decode"), &frame, &mut shown);
    }
    while keep(
        decoder.flush(&mut frame).expect("flush"),
        &frame,
        &mut shown,
    ) {}
    let mean = diffs.iter().sum::<f64>() / diffs.len().max(1) as f64;
    (shown, mean, costs)
}

#[test]
fn the_cutscene_is_decoded_in_decode_order_and_shown_in_display_order() {
    let Ok(folder) = std::env::var("PSXRS_DUMP_PS4_FOLDER") else {
        return;
    };
    let path = std::path::Path::new(&folder).join(MOVIE);
    let mut bytes = std::fs::read(&path).expect("the cutscene");
    bytes.truncate(READ_BYTES);
    let units = access_units(&bytes, UNITS);
    assert_eq!(units.len(), UNITS);

    let host = videodec_host();
    let mut raw = host.create(1920, 1080).expect("host decoder");
    let reorders = raw.display_order();
    let (raw_order, raw_mean, mut costs) = play(raw.as_mut(), &units);

    let mut shown = in_display_order(host.create(1920, 1080).expect("host decoder"));
    let (order, mean, _) = play(shown.as_mut(), &units);
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(
        sorted,
        (0..UNITS as u64).collect::<Vec<_>>(),
        "every picture once"
    );
    if reorders {
        // Media Foundation: already the order the slice headers give (the wrapper keeps it).
        assert_eq!(raw_order, order, "the host: display order");
    } else {
        assert_eq!(sorted, raw_order, "the host: decode order");
        assert_ne!(order, raw_order, "B-frames: display order differs");
    }
    costs.sort_unstable();
    eprintln!(
        "decode order: neighbour luma difference {raw_mean:.2}; display order {mean:.2}; \
         host decode us median {} p95 {} max {}; display order (decode index) {:?}",
        costs[costs.len() / 2],
        costs[costs.len() * 95 / 100],
        costs[costs.len() - 1],
        &order[..24]
    );
    assert!(
        reorders || mean < raw_mean,
        "display order is the smoother sequence"
    );
}
