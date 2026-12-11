#![allow(clippy::expect_used)]

//! The live sections are asked again only when their generation moved or the ones kept hold
//! none of the range (`HostSpans::holding`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use os::sections::{GuestSection, GuestSections};

use super::HostSpans;

#[derive(Default)]
struct Counted {
    generation: AtomicU64,
    sections: Mutex<Vec<GuestSection>>,
    asked: AtomicU64,
}

impl Counted {
    fn commit(&self, address: u64, size: u64) {
        let section = GuestSection {
            address,
            size,
            offset: address,
            serial: 0,
        };
        self.sections.lock().expect("sections").push(section);
    }
}

impl GuestSections for Counted {
    fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    fn live(&self) -> Vec<GuestSection> {
        self.asked.fetch_add(1, Ordering::AcqRel);
        self.sections.lock().expect("sections").clone()
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        Err("not opened in this test".into())
    }
}

fn holding(spans: &HostSpans, sections: &Counted, address: u64) -> Option<u64> {
    let holds = |section: &GuestSection| {
        section.address <= address && address < section.address + section.size
    };
    let found = spans.holding(sections, holds).expect("holding");
    found.map(|(section, _)| section.address)
}

#[test]
fn the_sections_are_asked_once_per_generation() {
    let (spans, sections) = (HostSpans::new(), Counted::default());
    sections.commit(0x1000, 0x1000);
    for _ in 0..3 {
        assert_eq!(holding(&spans, &sections, 0x1800), Some(0x1000));
    }
    assert_eq!(sections.asked.load(Ordering::Acquire), 1);
    sections.generation.fetch_add(1, Ordering::AcqRel);
    assert_eq!(holding(&spans, &sections, 0x1800), Some(0x1000));
    assert_eq!(sections.asked.load(Ordering::Acquire), 2);
}

#[test]
fn memory_committed_without_a_new_generation_is_found_by_asking_again() {
    let (spans, sections) = (HostSpans::new(), Counted::default());
    sections.commit(0x1000, 0x1000);
    assert_eq!(holding(&spans, &sections, 0x1800), Some(0x1000));
    sections.commit(0x8000, 0x1000);
    assert_eq!(holding(&spans, &sections, 0x8800), Some(0x8000));
    assert_eq!(holding(&spans, &sections, 0x9800), None);
    assert_eq!(sections.asked.load(Ordering::Acquire), 3);
}

fn removals(spans: &HostSpans, sections: &Counted, address: u64) -> u64 {
    let holds = |section: &GuestSection| {
        section.address <= address && address < section.address + section.size
    };
    let found = spans.holding(sections, holds).expect("holding");
    found
        .map(|(_, removals)| removals)
        .expect("a section holds it")
}

/// Imports are kept while memory only grows (a run that grows or joins another still holds
/// all it held), and let go of once a newer list no longer holds memory an older one did.
#[test]
fn only_memory_taken_away_moves_the_removal_count() {
    let (spans, sections) = (HostSpans::new(), Counted::default());
    sections.commit(0x10000, 0x4000);
    sections.commit(0x20000, 0x4000);
    assert_eq!(removals(&spans, &sections, 0x10000), 0);
    // The first run grows to join the second: both old runs are inside the new one.
    *sections.sections.lock().expect("sections") = Vec::new();
    sections.commit(0x10000, 0x14000);
    sections.generation.fetch_add(1, Ordering::AcqRel);
    assert_eq!(removals(&spans, &sections, 0x10000), 0);
    // Its upper half goes.
    *sections.sections.lock().expect("sections") = Vec::new();
    sections.commit(0x10000, 0x8000);
    sections.generation.fetch_add(1, Ordering::AcqRel);
    assert_eq!(removals(&spans, &sections, 0x10000), 1);
    sections.generation.fetch_add(1, Ordering::AcqRel);
    assert_eq!(removals(&spans, &sections, 0x10000), 1);
}
