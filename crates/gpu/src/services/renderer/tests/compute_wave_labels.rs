//! A wave-model dispatch's put-off labels (`compute_wave_labels.rs`, WAIT-FL step 2): those
//! that reach its planned stores land, the rest go on the queue ahead of it and stay put off;
//! one that may store anywhere or to an image, or a label the queue can't write, lands them
//! all as before.

use std::sync::Mutex;

use os::sections::{GuestSection, GuestSections};
use os::{GuestAccess, RegistryError};

use super::landed;
use crate::model::Error;

struct Sections;

impl GuestSections for Sections {
    fn generation(&self) -> u64 {
        0
    }
    fn live(&self) -> Vec<GuestSection> {
        Vec::new()
    }
    fn open(&self, _: &GuestSection) -> Result<u64, String> {
        Err("not opened in this test".into())
    }
}

/// Put-off words at their addresses; notes what was landed and how.
struct Guest {
    pending: Vec<(u64, u32)>,
    asked: Mutex<Vec<String>>,
    sections: Sections,
}

impl Guest {
    fn new(pending: &[(u64, u32)]) -> Self {
        let (pending, asked) = (pending.to_vec(), Mutex::default());
        let sections = Sections;
        Self {
            pending,
            asked,
            sections,
        }
    }
    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

impl GuestAccess for Guest {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(0);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }
    fn sections(&self) -> Option<&dyn GuestSections> {
        self.asked.lock().unwrap().push("every one".into());
        Some(&self.sections)
    }
    fn sections_for(&self, address: u64, length: u64) -> Option<&dyn GuestSections> {
        let text = format!("{address:#x}+{length:#x}");
        self.asked.lock().unwrap().push(text);
        Some(&self.sections)
    }
    fn queue_pending(&self, at: u64, bytes: u64, queue: &mut dyn FnMut(u64, u32) -> bool) -> bool {
        let reached = self
            .pending
            .iter()
            .filter(|(it, _)| at <= *it && *it - at < bytes);
        reached
            .into_iter()
            .all(|&(address, word)| queue(address, word))
    }
}

fn run(guest: &Guest, planned: (Option<&[(u64, u64)]>, bool), queues: bool) -> Vec<(u64, u32)> {
    let mut queued = Vec::new();
    let mut ahead = |address, word| {
        queued.push((address, word));
        Ok::<bool, Error>(queues)
    };
    assert!(landed(guest, planned, &mut ahead).unwrap().is_some());
    queued
}

#[test]
fn labels_reaching_the_stores_land_and_the_rest_go_on_the_queue_ahead_of_the_dispatch() {
    let guest = Guest::new(&[(0x1000, 7), (0x9000, 8)]);
    let queued = run(&guest, (Some(&[(0x5000, 0x100)]), false), true);
    assert_eq!(queued, [(0x1000, 7), (0x9000, 8)]);
    // The store's range, padded, landed; nothing else was landed.
    assert_eq!(guest.asked(), ["0x4f00+0x300", "0x0+0x0"]);
}

#[test]
fn a_dispatch_that_may_store_anywhere_or_to_an_image_lands_every_label() {
    let guest = Guest::new(&[(0x1000, 7)]);
    assert!(run(&guest, (None, false), true).is_empty());
    assert!(run(&guest, (Some(&[]), true), true).is_empty());
    assert_eq!(guest.asked(), ["every one", "every one"]);
}

#[test]
fn a_label_the_queue_cannot_write_lands_them_all() {
    let guest = Guest::new(&[(0x1000, 7)]);
    assert_eq!(run(&guest, (Some(&[]), false), false), [(0x1000, 7)]);
    assert_eq!(guest.asked(), ["every one"]);
}
