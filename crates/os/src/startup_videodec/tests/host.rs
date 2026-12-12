//! `sceVideodecDecode` and `sceVideodecFlush` over this machine's decoder (Media Foundation),
//! fed `tests/data/flat_200x90.h264` (8 flat pictures, luma 16 + 24 x display index): the
//! picture info carries each picture's own unit's pts and attached value in display order,
//! the console's sizes and crops, and the flush hands back the held pictures one a call.

use std::sync::Arc;

use super::{
    AU, CTRL, FRAME, Guest, INPUT, OUT, PIXELS, created_with, flushing, picture, put, run,
};
use crate::Value;
use crate::videodec::videodec_host;

const STREAM: &[u8] = include_bytes!("../../../tests/data/flat_200x90.h264");
const FRAME_BYTES: u64 = 256 * 96 * 3 / 2;
/// Decode index of each picture in display order (from the slice headers' POC).
const DISPLAY: [u64; 8] = [0, 2, 3, 1, 5, 6, 4, 7];

/// The access units: parameter sets go with the slice after them; one slice a picture.
fn units() -> Vec<&'static [u8]> {
    let starts: Vec<usize> = (0..STREAM.len() - 3)
        .filter(|&at| STREAM[at..at + 3] == [0, 0, 1])
        .collect();
    let (mut units, mut begin) = (Vec::new(), 0);
    for (index, &start) in starts.iter().enumerate() {
        if matches!(STREAM[start + 3] & 0x1f, 1 | 5) {
            let end = starts.get(index + 1).map_or(STREAM.len(), |&next| next - 1);
            units.push(&STREAM[begin..end]);
            begin = end;
        }
    }
    units
}

fn word(memory: &std::sync::Mutex<Vec<u8>>, address: u64) -> u32 {
    let at = address as usize;
    u32::from_le_bytes(memory.lock().unwrap()[at..at + 4].try_into().unwrap())
}

#[test]
fn the_host_decoder_gives_the_title_display_order_and_the_flush_its_held_pictures() {
    let (state, memory) = created_with(videodec_host());
    memory
        .lock()
        .unwrap()
        .resize((PIXELS + FRAME_BYTES) as usize, 0);
    put(&memory, FRAME + 16, FRAME_BYTES);
    let guest = Guest(Arc::clone(&memory), vec![CTRL, INPUT, FRAME, OUT]);
    let mut seen = Vec::new();
    for (index, au) in units().into_iter().enumerate() {
        memory.lock().unwrap()[AU as usize..AU as usize + au.len()].copy_from_slice(au);
        let index = index as u64;
        for (offset, value) in [(8, AU), (16, au.len() as u64), (24, 100 + index)] {
            put(&memory, INPUT + offset, value);
        }
        put(&memory, INPUT + 40, 0x7000 + index);
        assert_eq!(run::decode(&state, &guest).unwrap(), Value::Integer(0));
        seen.extend(picture(&memory));
    }
    let before_flush = seen.len();
    loop {
        let flushed = run::flush(&state, &flushing(&memory)).unwrap();
        assert_eq!(flushed, Value::Integer(0));
        let Some(shown) = picture(&memory) else { break };
        seen.push(shown);
    }
    assert!(
        before_flush < seen.len(),
        "the flush hands back what was held"
    );
    let expected: Vec<(u64, u64, u8)> = DISPLAY
        .iter()
        .enumerate()
        .map(|(shown, &unit)| (100 + unit, 0x7000 + unit, 16 + 24 * shown as u8))
        .collect();
    assert_eq!(seen, expected);
    // The last picture's info: width (align 16), pitch, padded height, then the crops.
    let fields = [16, 20, 24].map(|offset| word(&memory, OUT + offset));
    assert_eq!(fields, [208, 256, 96]);
    let crops = [0, 4, 8, 12].map(|offset| word(&memory, OUT + 48 + 18 + offset));
    assert_eq!(crops, [0, 56, 0, 6]);
}
