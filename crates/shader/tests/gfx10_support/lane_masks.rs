//! What the lane shapes run with.

/// Every lane, no lane, one lane (the first, the last, one between), every lane but the
/// first, halves, and three mixed ones.
const MASKS: [u32; 12] = [
    0xffff_ffff,
    0,
    1,
    0x8000_0000,
    0x0000_0400,
    0xffff_fffe,
    0xffff_0000,
    0x0000_ffff,
    0xaaaa_aaaa,
    0x5555_5555,
    0x9e37_79b9,
    0x7f4a_7c14,
];

/// What s0 to s3 hold: a value to share (one of two), every pair of masks, and a third mask
/// that changes with them.
pub fn inputs() -> impl Iterator<Item = [u32; 4]> {
    let pairs = MASKS
        .into_iter()
        .flat_map(|first| MASKS.map(|second| [first, second]));
    pairs.enumerate().map(|(index, [first, second])| {
        let shared = [0xabcd_0123, 0][index % 2];
        [shared, first, second, MASKS[(index * 5 + 3) % MASKS.len()]]
    })
}
