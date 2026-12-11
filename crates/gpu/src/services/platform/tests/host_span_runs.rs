#![allow(clippy::expect_used)]

//! A range that crosses from one live section into the next (`host_span_runs.rs`): which
//! sections hold it, and, with real sections on Windows, that it is one run of this process's
//! memory holding both sections' words.

use os::sections::GuestSection;

use super::{Run, run};

fn section(address: u64, size: u64) -> GuestSection {
    GuestSection {
        address,
        size,
        offset: 0,
        serial: address,
    }
}

#[test]
fn a_range_inside_one_section_is_that_section_alone() {
    let list = [section(0x1_0000, 0x1_0000), section(0x2_0000, 0x1_0000)];
    let found = run(&list, 0x1_8000, 0x2_0000).expect("held");
    assert_eq!(found.first, list[0]);
    assert!(found.rest.is_empty());
    assert_eq!(found.end(), 0x2_0000);
}

/// First Light's V#: it starts 0x2000 into a 512 MiB section and ends 0x1e0_0000 into the
/// next one (docs/waves/FLWIN.md A1).
#[test]
fn a_range_crossing_into_the_next_section_is_a_run_of_both() {
    let list = [
        section(0x8_4802_0000, 0x2000_0000),
        section(0x8_6802_0000, 0xb7ff_0000),
    ];
    let (address, bytes) = (0x8_4802_2000, 0x21df_e000);
    let found = run(&list, address, address + bytes).expect("held");
    let (first, rest) = (list[0], vec![list[1]]);
    assert_eq!(found, Run { first, rest });
    assert_eq!(found.end(), 0x8_6802_0000 + 0xb7ff_0000);
}

#[test]
fn a_run_takes_as_many_sections_as_the_range_crosses() {
    let list = [
        section(0x1_0000, 0x1_0000),
        section(0x2_0000, 0x1_0000),
        section(0x3_0000, 0x1_0000),
        section(0x4_0000, 0x1_0000),
    ];
    let found = run(&list, 0x1_fffc, 0x3_0004).expect("held");
    assert_eq!(found.rest, vec![list[1], list[2]]);
}

#[test]
fn a_gap_inside_the_range_or_a_range_past_the_last_section_is_not_held() {
    let list = [section(0x1_0000, 0x1_0000), section(0x3_0000, 0x1_0000)];
    assert!(run(&list, 0x1_8000, 0x3_8000).is_none());
    assert!(run(&list, 0x3_8000, 0x4_0004).is_none());
    assert!(run(&list, 0x8000, 0x1_8000).is_none());
    // Nothing read at the end of a section is still inside it.
    assert!(run(&list, 0x2_0000, 0x2_0000).is_some());
}

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../owned_sections.rs"]
mod owned_sections;

#[cfg(windows)]
mod mapped {
    use super::super::super::HostSpans;
    use super::owned_sections::OwnedSections;

    const STEP: u64 = 0x1_0000;
    const GUEST: u64 = 0x8_4802_0000;

    fn words(first: u32) -> Vec<u32> {
        (0..STEP as u32 / 4).map(|index| first + index).collect()
    }

    /// The words of `span`'s range as this process's memory holds them.
    fn held(span: &super::super::super::HostSpan) -> Vec<u32> {
        let pointer = (span.base + span.offset as usize) as *const u32;
        // SAFETY: the span is of views these spans mapped and keep, `bytes` long from there.
        let words = unsafe { std::slice::from_raw_parts(pointer, span.bytes as usize / 4) };
        words.to_vec()
    }

    #[test]
    fn two_neighbouring_sections_are_one_run_of_host_memory() {
        let (spans, sections) = (HostSpans::new(), OwnedSections::default());
        sections.add(GUEST, &words(0x1000_0000)).expect("the first");
        sections
            .add(GUEST + STEP, &words(0x2000_0000))
            .expect("the second");
        // The last two words of the first and the first two of the second.
        let range = spans.range(&sections, GUEST + STEP - 8, 16);
        let span = range.expect("ranged").expect("one span");
        let last = 0x1000_0000 + STEP as u32 / 4;
        assert_eq!(held(&span), [last - 2, last - 1, 0x2000_0000, 0x2000_0001]);
        // The import holds both sections, from the first one's start.
        assert_eq!(span.offset, STEP - 8);
        assert_eq!(span.import, 2 * STEP);
    }

    #[test]
    fn sections_apart_in_the_guest_are_not_one_range() {
        let (spans, sections) = (HostSpans::new(), OwnedSections::default());
        sections.add(GUEST, &words(1)).expect("the first");
        sections
            .add(GUEST + 2 * STEP, &words(2))
            .expect("the second");
        let across = spans.range(&sections, GUEST + STEP - 8, STEP + 16);
        assert!(across.expect("ranged").is_none());
        let inside = spans
            .range(&sections, GUEST + 2 * STEP, 16)
            .expect("ranged");
        assert_eq!(held(&inside.expect("one span")), [2, 3, 4, 5]);
    }
}
