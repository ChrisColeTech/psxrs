use super::super::kinds::{Kind, Place};
use super::{again, begin, draw_begins};
use crate::services::measured::{done, measuring_alone, read, submit};

/// A submit's reads of a place its draw read before are counted with their bytes, per kind;
/// the same place in the next draw is not.
#[test]
fn repeats_in_a_draw_are_counted_per_kind() {
    let _alone = measuring_alone();
    let open = submit();
    draw_begins();
    (0..3).for_each(|_| read(Kind::Descriptors, 0x40, 8, || ()));
    read(Kind::Buffers, 0x40, 8, || ());
    draw_begins();
    read(Kind::Descriptors, 0x40, 8, || ());
    drop(open);
    let totals = std::mem::take(&mut done().0);
    let same = |kind: Kind| totals.reads[kind as usize].same_draw;
    assert_eq!(
        (same(Kind::Descriptors).0, same(Kind::Descriptors).1),
        (2, 16)
    );
    assert_eq!(same(Kind::Buffers).0, 0);
}

/// Only exactly the same kind and range read again by the same draw counts; a new draw starts
/// from nothing.
#[test]
fn only_exact_repeats_in_one_draw_count() {
    begin();
    let place = Place(Kind::Descriptors, 0x1000, 8);
    assert!(!again(place));
    assert!(again(place));
    assert!(
        !again(Place(Kind::Descriptors, 0x1000, 4)),
        "another length"
    );
    assert!(
        !again(Place(Kind::Descriptors, 0x1004, 8)),
        "another address"
    );
    assert!(!again(Place(Kind::Buffers, 0x1000, 8)), "another kind");
    begin();
    assert!(!again(place), "a new draw");
}
