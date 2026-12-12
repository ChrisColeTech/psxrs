//! This machine's video decoder (Media Foundation on Windows) over a small known stream:
//! `data/flat_200x90.h264`, 8 flat pictures (luma 16 + 24 x display index, chroma 128) coded
//! I P B B P B B P with no SEI (ffmpeg's libx264 at qp 8; ffmpeg decodes it to exactly those
//! values). The pictures come back in display order, each with its own unit's pts and attached
//! value, at the console's pitch (align 64) and padded height (align 16).
#![cfg(windows)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use os::{Picture, VideoDecoder, videodec_host};

const STREAM: &[u8] = include_bytes!("data/flat_200x90.h264");
const WIDTH: usize = 200;
const HEIGHT: usize = 90;
const PITCH: usize = 256;
const PADDED: usize = 96;
const FRAME_BYTES: usize = PITCH * PADDED * 3 / 2;
/// The bytes the decoder must not touch: the columns between the width and the pitch.
const UNTOUCHED: u8 = 0xee;
/// Decode index of each picture in display order (from the slice headers' POC).
const DISPLAY: [u64; 8] = [0, 2, 3, 1, 5, 6, 4, 7];

/// The access units: parameter sets go with the slice after them; one slice a picture.
fn units() -> Vec<&'static [u8]> {
    let mut starts = Vec::new();
    for at in 0..STREAM.len() - 3 {
        if STREAM[at..at + 3] == [0, 0, 1] {
            starts.push(if at > 0 && STREAM[at - 1] == 0 {
                at - 1
            } else {
                at
            });
        }
    }
    let mut units = Vec::new();
    let mut begin = 0;
    for (index, &start) in starts.iter().enumerate() {
        let header = STREAM[start..].iter().position(|&b| b == 1).unwrap() + start + 1;
        if matches!(STREAM[header] & 0x1f, 1 | 5) {
            let end = starts.get(index + 1).copied().unwrap_or(STREAM.len());
            units.push(&STREAM[begin..end]);
            begin = end;
        }
    }
    units
}

/// Checks one picture against display index `shown`: its fields and every byte it writes.
fn check(picture: Picture, frame: &[u8], shown: usize) {
    let unit = DISPLAY[shown];
    assert_eq!(picture.width as usize, WIDTH);
    assert_eq!(picture.height as usize, HEIGHT);
    assert_eq!(picture.pitch as usize, PITCH);
    assert_eq!(picture.padded_height as usize, PADDED);
    assert_eq!(
        (picture.pts, picture.attached),
        (1000 + unit, 0x7000 + unit)
    );
    let luma = 16 + 24 * shown as u8;
    for row in 0..PADDED * 3 / 2 {
        let expected = if row < PADDED { luma } else { 128 };
        let line = &frame[row * PITCH..(row + 1) * PITCH];
        assert!(
            line[..WIDTH].iter().all(|&b| b == expected),
            "row {row} of picture {shown}"
        );
        assert!(
            line[WIDTH..].iter().all(|&b| b == UNTOUCHED),
            "row {row}: past the width"
        );
    }
}

/// Every unit, then flushes until none is held: the pictures in the order handed out, and how
/// many came out before the flush.
fn play(decoder: &mut dyn VideoDecoder, units: &[&[u8]]) -> (Vec<Picture>, usize) {
    let mut frame = vec![UNTOUCHED; FRAME_BYTES];
    let mut shown = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        let index = index as u64;
        let picture = decoder.decode(unit, 1000 + index, 0x7000 + index, &mut frame);
        if let Some(picture) = picture.expect("decode") {
            check(picture, &frame, shown.len());
            shown.push(picture);
            frame.fill(UNTOUCHED);
        }
    }
    let before_flush = shown.len();
    while let Some(picture) = decoder.flush(&mut frame).expect("flush") {
        check(picture, &frame, shown.len());
        shown.push(picture);
        frame.fill(UNTOUCHED);
    }
    (shown, before_flush)
}

#[test]
fn a_known_stream_decodes_to_its_pictures_in_display_order() {
    let units = units();
    assert_eq!(units.len(), 8);
    let mut decoder = videodec_host().create(1920, 1080).expect("decoder");
    assert!(
        decoder.display_order(),
        "Media Foundation reorders by itself"
    );
    let (shown, before_flush) = play(decoder.as_mut(), &units);
    let order: Vec<u64> = shown
        .iter()
        .map(|picture| picture.attached - 0x7000)
        .collect();
    assert_eq!(order, DISPLAY);
    assert!(before_flush < 8, "the flush hands back the held pictures");
    eprintln!(
        "{before_flush} pictures before the flush, {} at it",
        8 - before_flush
    );
    assert_eq!(
        decoder.flush(&mut vec![0; FRAME_BYTES]).expect("flush"),
        None
    );
}

#[test]
fn reset_drops_held_pictures_and_the_stream_decodes_again() {
    let units = units();
    let mut decoder = videodec_host()
        .create(WIDTH as i32, HEIGHT as i32)
        .expect("decoder");
    let mut frame = vec![UNTOUCHED; FRAME_BYTES];
    for (index, unit) in units[..4].iter().enumerate() {
        decoder
            .decode(unit, index as u64, index as u64, &mut frame)
            .expect("decode");
    }
    decoder.reset();
    assert_eq!(
        decoder.flush(&mut frame).expect("flush"),
        None,
        "nothing held"
    );
    let (shown, _) = play(decoder.as_mut(), &units);
    assert_eq!(shown.len(), 8);
}

#[test]
fn a_small_frame_gets_the_picture_info_but_no_bytes() {
    let units = units();
    let host = videodec_host();
    let mut decoder = host.create(0, 0).expect("decoder");
    let mut small = vec![UNTOUCHED; FRAME_BYTES - 1];
    let mut pictures = Vec::new();
    for unit in &units {
        pictures.extend(decoder.decode(unit, 0, 0, &mut small).expect("decode"));
    }
    while let Some(picture) = decoder.flush(&mut small).expect("flush") {
        pictures.push(picture);
    }
    assert_eq!(pictures.len(), 8);
    assert!(small.iter().all(|&b| b == UNTOUCHED), "nothing written");
    drop(decoder);
    let mut again = host.create(0, 0).expect("a decoder after one was deleted");
    assert_eq!(play(again.as_mut(), &units).0.len(), 8);
}
