//! The order the title gets its pictures in: behind the display-order wrapper for a host in
//! decode order (VideoToolbox), straight from a host that reorders itself (Media Foundation).

use std::sync::Arc;

use super::{AU, CTRL, FRAME, Guest, INPUT, OUT, created, flushing, get, picture, put, run};
use crate::Value;
use crate::videodec::tests::writer::{Params, access_unit};

const MOVIE: Params = Params {
    poc_type: 0,
    reorder: Some(2),
    scaling_list: false,
};

/// A host that already reorders is not put behind the display-order wrapper: the stream's
/// first unit (reorder depth 2) gets its picture at once instead of after two more units.
#[test]
fn a_host_in_display_order_is_not_wrapped() {
    for (reorders, expected) in [(true, Some((5, 0x7000, 1))), (false, None)] {
        let (state, memory) = created(reorders);
        let mut au = access_unit(MOVIE, true, true, 0, 0);
        au.extend([0, 0, 1, 6, 1]);
        memory.lock().unwrap()[AU as usize..AU as usize + au.len()].copy_from_slice(&au);
        for (offset, value) in [(8, AU), (16, au.len() as u64), (24, 5), (40, 0x7000)] {
            put(&memory, INPUT + offset, value);
        }
        let guest = Guest(Arc::clone(&memory), vec![CTRL, INPUT, FRAME, OUT]);
        assert_eq!(run::decode(&state, &guest).unwrap(), Value::Integer(0));
        assert_eq!(
            picture(&memory),
            expected,
            "display order claimed: {reorders}"
        );
    }
}

#[test]
fn decode_and_flush_hand_the_title_its_pictures_in_display_order() {
    let (state, memory) = created(false);
    // I0 P3 B1 B2 P6 B4 B5 in decode order; POC = 2 x display index; pts = display index.
    const UNITS: [(bool, bool, u32, u32); 7] = [
        (true, true, 0, 0),
        (false, true, 1, 6),
        (false, false, 2, 2),
        (false, false, 2, 4),
        (false, true, 2, 12),
        (false, false, 3, 8),
        (false, false, 3, 10),
    ];
    let units = UNITS.into_iter();
    let guest = Guest(Arc::clone(&memory), vec![CTRL, INPUT, FRAME, OUT]);
    let mut seen = Vec::new();
    for (index, (idr, reference, num, count)) in units.enumerate() {
        let mut au = access_unit(MOVIE, idr, reference, num, count);
        au.extend([0, 0, 1, 6, index as u8 + 1]);
        memory.lock().unwrap()[AU as usize..AU as usize + au.len()].copy_from_slice(&au);
        put(&memory, INPUT + 8, AU);
        put(&memory, INPUT + 16, au.len() as u64);
        put(&memory, INPUT + 24, u64::from(count / 2));
        put(&memory, INPUT + 40, 0x7000 + index as u64);
        assert_eq!(run::decode(&state, &guest).unwrap(), Value::Integer(0));
        seen.push(picture(&memory));
    }
    loop {
        let flushed = run::flush(&state, &flushing(&memory)).unwrap();
        assert_eq!(flushed, Value::Integer(0));
        seen.push(picture(&memory));
        if seen.last() == Some(&None) {
            break;
        }
    }
    let pts: Vec<Option<u64>> = seen
        .iter()
        .map(|shown| shown.map(|(pts, _, _)| pts))
        .collect();
    // None for the first two units, display order from the third, the rest at the flush.
    let shown = (0..7).map(Some);
    let expected: Vec<_> = [None, None]
        .into_iter()
        .chain(shown)
        .chain([None])
        .collect();
    assert_eq!(pts, expected);
    // Display index 3 was the second unit decoded: attached 0x7001, its pixels marked 2.
    assert_eq!(seen[5], Some((3, 0x7001, 2)));
    assert_eq!(get(&memory, OUT), 112, "the picture info's size");
}
