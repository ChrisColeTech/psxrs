use super::Open;

/// A range read again in its draw, again in a later draw of its buffer, and in the next
/// buffer, which starts from nothing. The same address with another length is another range.
#[test]
fn repeats_are_told_apart_by_draw_and_by_buffer() {
    let mut open = Open::default();
    let reads = |open: &mut Open, ranges: &[(u64, u64)]| {
        ranges
            .iter()
            .map(|range| open.read(*range))
            .collect::<Vec<_>>()
    };
    let first = [(0x1000, 64), (0x1000, 64), (0x2000, 64), (0x2000, 128)];
    assert_eq!(reads(&mut open, &first), [None, Some(1), None, None]);
    open.draw.clear();
    let second = [(0x1000, 64), (0x1000, 64), (0x3000, 64)];
    assert_eq!(reads(&mut open, &second), [Some(2), Some(1), None]);
    open = Open::default();
    assert_eq!(reads(&mut open, &[(0x1000, 64)]), [None]);
}
