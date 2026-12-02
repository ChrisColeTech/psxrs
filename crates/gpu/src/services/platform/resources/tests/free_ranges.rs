use super::FreeRanges;

/// Ranges are taken first fit, never twice, and only while they fit.
#[test]
fn ranges_are_taken_first_fit_and_never_twice() {
    let mut ranges = FreeRanges::new(100);
    assert_eq!(ranges.take(30), Some(0));
    assert_eq!(ranges.take(30), Some(30));
    assert_eq!(ranges.take(50), None, "40 left");
    assert_eq!(ranges.take(40), Some(60));
    assert_eq!(ranges.take(1), None, "full");
    assert_eq!(ranges.take(0), None, "an empty range");
    assert!(!ranges.is_empty());
}

/// A range given back joins the free ranges it touches, before and after, and is taken again;
/// one given back between two taken ones stays apart.
#[test]
fn ranges_given_back_merge_with_their_neighbours() {
    let mut ranges = FreeRanges::new(100);
    let [a, b, c, d] = [10, 20, 30, 40].map(|length| ranges.take(length).expect("room"));
    assert_eq!([a, b, c, d], [0, 10, 30, 60]);
    ranges.give(b, 20);
    assert_eq!(ranges.ranges(), [(10, 20)], "between two taken");
    ranges.give(a, 10);
    assert_eq!(ranges.ranges(), [(0, 30)], "after a free one");
    ranges.give(d, 40);
    assert_eq!(ranges.ranges(), [(0, 30), (60, 40)]);
    assert_eq!(ranges.take(35), Some(60), "the first that fits");
    assert_eq!(ranges.ranges(), [(0, 30), (95, 5)]);
    ranges.give(60, 35);
    ranges.give(c, 30);
    assert_eq!(ranges.ranges(), [(0, 100)], "before and after");
    assert!(ranges.is_empty());
    assert_eq!(ranges.take(100), Some(0));
}
