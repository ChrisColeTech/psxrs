use super::super::Pages;
use crate::constants::guest::{WATCH_DEVICE_PAGES, WATCH_PAGE};

/// A look's stamp over pages nothing has listed yet.
fn looked() -> (Pages, u64) {
    let mut pages = Pages::default();
    let stamp = pages.record(0..4);
    (pages, stamp)
}

/// First Light's face (FLWIN-PIC P1): a dispatch rewrites the skinned vertices every frame and
/// no CPU store touches them. Before the device's side existed, nothing listed those pages,
/// so the look after the dispatch called them unchanged and the draw used its old copy.
#[test]
fn a_range_the_device_wrote_is_changed_since_an_earlier_look() {
    let (mut pages, stamp) = looked();
    let vertices = (0x8_6ff7_8100, 0x2_6000);
    let first = vertices.0 / WATCH_PAGE;
    let last = (vertices.0 + vertices.1 - 1) / WATCH_PAGE;
    assert!(pages.unchanged(first..=last, stamp), "nothing wrote it yet");
    pages.device_wrote(&[vertices]);
    assert!(!pages.unchanged(first..=last, stamp));
    assert!(!pages.unchanged(last..=last, stamp), "its last page");
    let runs = pages.written_pages(first - 8..=last + 8, stamp);
    let runs = runs.expect("the record reaches back to the stamp");
    assert_eq!(runs.len(), 1, "one run of pages");
    assert_eq!(runs[0], first..=last, "only its own pages are read again");
    assert!(
        pages.unchanged(last + 1..=last + 100, stamp),
        "the pages after it"
    );
    assert!(
        pages.unchanged(first - 100..=first - 1, stamp),
        "and before it"
    );
}

#[test]
fn a_look_after_the_device_wrote_is_unchanged_again() {
    let (mut pages, _) = looked();
    pages.device_wrote(&[(0x10_0000, 0x100)]);
    let after = pages.record([7]);
    assert!(pages.unchanged(0x100..=0x100, after));
}

/// A wave-model log that overflowed names every imported range (gigabytes): recorded as one
/// changed range, read whole again, not millions of pages.
#[test]
fn a_large_range_is_changed_whole() {
    let (mut pages, stamp) = looked();
    let bytes = (WATCH_DEVICE_PAGES + 1) * WATCH_PAGE;
    pages.device_wrote(&[(0x4000_0000, bytes), (0, 0)]);
    let first = 0x4000_0000 / WATCH_PAGE;
    assert!(!pages.unchanged(first + 10..=first + 10, stamp));
    assert_eq!(
        pages.written_pages(first..=first + 1, stamp),
        None,
        "read whole"
    );
    assert!(pages.last.len() < 10, "no page of it was listed one by one");
    assert!(pages.unchanged(first - 10..=first - 1, stamp));
}
