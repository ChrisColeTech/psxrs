#![allow(clippy::expect_used, clippy::panic)]

//! Kept tables with no device: what a use brings against what the device has, and what is
//! read for it.

use std::sync::Mutex;

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};
use shader::ImageShape;

use super::KeptTables;
use crate::model::descriptors::Texture;
use crate::services::renderer::request::{TableEntry, TableKey, TableKind, TableUse};

pub(super) const AT: u64 = 0x1000;

fn stamp(epoch: u64) -> Stamp {
    Stamp { epoch, layout: 0 }
}

/// Memory with a write watch: each look answers the next epoch, unchanged or not, and
/// `written` is what `written_since` answers.
pub(super) struct Guest {
    bytes: Mutex<Vec<u8>>,
    epoch: Mutex<u64>,
    pub unchanged: Mutex<bool>,
    pub written: Mutex<Option<Vec<(u64, u64)>>>,
    reads: Mutex<Vec<(u64, usize)>>,
}

impl Guest {
    pub fn new(length: usize) -> Self {
        Self {
            bytes: Mutex::new(vec![0; AT as usize + length]),
            epoch: Mutex::new(0),
            unchanged: Mutex::new(false),
            written: Mutex::new(None),
            reads: Mutex::default(),
        }
    }

    pub fn put(&self, address: u64, words: &[u32]) {
        let mut bytes = self.bytes.lock().expect("bytes");
        for (index, word) in words.iter().enumerate() {
            let at = address as usize + index * 4;
            bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }

    pub fn reads(&self) -> Vec<(u64, usize)> {
        std::mem::take(&mut *self.reads.lock().expect("reads"))
    }
}

impl GuestAccess for Guest {
    fn read(&self, address: u64, into: &mut [u8]) -> Result<(), RegistryError> {
        self.reads
            .lock()
            .expect("reads")
            .push((address, into.len()));
        let at = address as usize;
        into.copy_from_slice(&self.bytes.lock().expect("bytes")[at..at + into.len()]);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn watch(&self, _: u64, _: u64, _: Option<Stamp>) -> Watched {
        let mut epoch = self.epoch.lock().expect("epoch");
        *epoch += 1;
        Watched {
            stamp: Some(stamp(*epoch)),
            unchanged: *self.unchanged.lock().expect("unchanged"),
        }
    }

    fn written_since(&self, _: u64, _: u64, _: Stamp) -> Option<Vec<(u64, u64)>> {
        self.written.lock().expect("written").clone()
    }
}

pub(super) fn images(entries: u32) -> TableKey {
    TableKey {
        address: AT,
        entries,
        kind: TableKind::Images(ImageShape::Plane),
    }
}

/// A use whose entries are made as nulls: only which changed matters here. No T# shows a
/// target.
fn use_of(tables: &KeptTables, key: TableKey, guest: &Guest) -> TableUse {
    let made = |_, _| Ok(TableEntry::Null);
    let never = |_: &[u32; 8]| false;
    tables.use_of(key, (guest, (0, &never)), made).expect("use")
}

pub(super) fn elements(used: &TableUse) -> Vec<u32> {
    used.changes.iter().map(|it| it.element).collect()
}

#[test]
fn a_new_table_brings_its_entries_that_are_not_zeros_then_only_what_changed() {
    let (key, guest) = (images(256), Guest::new(256 * 32));
    guest.put(AT + 3 * 32, &[1, 2, 3, 4, 5, 6, 7, 8]);
    guest.put(AT + 200 * 32, &[9]);
    let mut tables = KeptTables::default();
    let first = use_of(&tables, key, &guest);
    assert_eq!((elements(&first), first.step), (vec![3, 200], 0));
    assert_eq!(first.changes[0].words, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(guest.reads(), [(AT, 256 * 32)]);
    tables.take(&first);
    // Unchanged since the look: nothing read, nothing brought.
    *guest.unchanged.lock().expect("unchanged") = true;
    let same = use_of(&tables, key, &guest);
    assert_eq!((same.changes.len(), same.step), (0, 1));
    assert_eq!(guest.reads(), []);
    tables.take(&same);
    // One page written: only it is read, and only its changed entry brought.
    *guest.unchanged.lock().expect("unchanged") = false;
    *guest.written.lock().expect("written") = Some(vec![(AT + 0x1000, 0x1000)]);
    guest.put(AT + 130 * 32, &[7]);
    guest.put(AT + 200 * 32, &[0]);
    let changed = use_of(&tables, key, &guest);
    assert_eq!(guest.reads(), [(AT + 0x1000, 0x1000)]);
    assert_eq!((elements(&changed), changed.step), (vec![130, 200], 1));
    tables.take(&changed);
    let after = use_of(&tables, key, &guest);
    assert_eq!((after.changes.len(), after.step), (0, 2));
}

#[test]
fn a_new_table_of_s_sharps_brings_every_element_and_the_one_past_them() {
    let guest = Guest::new(4 * 16);
    guest.put(AT + 16, &[5]);
    let key = TableKey {
        address: AT,
        entries: 4,
        kind: TableKind::Samplers,
    };
    let mut tables = KeptTables::default();
    let first = use_of(&tables, key, &guest);
    assert_eq!(elements(&first), [0, 1, 2, 3, 4]);
    assert_eq!(first.changes[1].words, [5, 0, 0, 0, 0, 0, 0, 0]);
    tables.take(&first);
    *guest.written.lock().expect("written") = Some(vec![(AT, 0x1000)]);
    let after = use_of(&tables, key, &guest);
    assert_eq!(after.changes.len(), 0);
}

/// When the drawn targets change, a T# whose memory became a target is brought again, though
/// its words didn't change and memory is unchanged; one brought as a target, and still one,
/// isn't.
#[test]
fn a_texture_whose_memory_became_a_target_is_brought_again() {
    let (key, guest) = (images(8), Guest::new(8 * 32));
    guest.put(AT + 32, &[1]);
    guest.put(AT + 64, &[2]);
    let mut tables = KeptTables::default();
    let is_target = |words: &[u32; 8]| words[0] == 2;
    let texture = Texture::from_words([0x6000, 10 << 20, 0, 0x9080_0fac, 63 << 13, 0, 0, 0]);
    let made = |_, words: [u32; 8]| match words[0] {
        2 => Ok(TableEntry::Target(0, texture)),
        _ => Ok(TableEntry::Null),
    };
    let first = tables
        .use_of(key, (&guest, (1, &is_target)), made)
        .expect("use");
    assert_eq!(elements(&first), [1, 2]);
    tables.take(&first);
    *guest.unchanged.lock().expect("unchanged") = true;
    let both = |_: &[u32; 8]| true;
    let again = tables.use_of(key, (&guest, (2, &both)), made).expect("use");
    assert_eq!((elements(&again), again.targets), (vec![1], 2));
    tables.take(&again);
    let same = tables.use_of(key, (&guest, (2, &both)), made).expect("use");
    assert_eq!(same.changes.len(), 0);
}

/// o10: a draw made again after a read-back builds its table's first use again; the use made
/// for the build before is taken as it is while the table is unchanged, nothing made again.
#[test]
fn a_use_not_queued_is_taken_again_by_the_next_build() {
    let (key, guest) = (images(64), Guest::new(64 * 32));
    guest.put(AT + 5 * 32, &[1]);
    let tables = KeptTables::default();
    let never = |_: &[u32; 8]| false;
    let calls = std::cell::Cell::new(0);
    let made = |_, _| {
        calls.set(calls.get() + 1);
        Ok(TableEntry::Null)
    };
    let first = tables
        .use_of(key, (&guest, (0, &never)), made)
        .expect("use");
    assert_eq!((elements(&first), calls.get()), (vec![5], 1));
    *guest.unchanged.lock().expect("unchanged") = true;
    let again = tables
        .use_of(key, (&guest, (0, &never)), made)
        .expect("use");
    assert_eq!(
        (elements(&again), again.stamp, calls.get()),
        (vec![5], first.stamp, 1)
    );
    // Changed since: made again.
    *guest.unchanged.lock().expect("unchanged") = false;
    let changed = tables
        .use_of(key, (&guest, (0, &never)), made)
        .expect("use");
    assert_eq!((elements(&changed), calls.get()), (vec![5], 2));
}

#[test]
fn an_entry_no_rule_takes_refuses_the_use() {
    let (key, guest) = (images(4), Guest::new(4 * 32));
    guest.put(AT + 32, &[1]);
    let tables = KeptTables::default();
    let refused = |element: u32, _| Err(crate::model::Error::Unsupported(format!("{element}")));
    let never = |_: &[u32; 8]| false;
    let Err(error) = tables.use_of(key, (&guest, (0, &never)), refused) else {
        panic!("taken");
    };
    assert!(error.to_string().contains('1'), "{error}");
}
