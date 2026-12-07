#![allow(clippy::expect_used)]

//! A use not queued as the next build's base, and pending elements brought by later uses.

use std::cell::RefCell;
use std::collections::HashMap;

use super::KeptTables;
use super::tests::{AT, Guest, elements, images};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::renderer::request::TableEntry;

/// Each T# as a target at its own element, or the element that had its words first in the use.
fn by_element() -> impl FnMut(u32, [u32; 8]) -> Result<TableEntry, Error> {
    let texture = Texture::from_words([0x6000, 10 << 20, 0, 0x9080_0fac, 63 << 13, 0, 0, 0]);
    let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
    move |element, words| match seen.get(&words) {
        Some(first) => Ok(TableEntry::As(*first)),
        None => {
            seen.insert(words, element);
            Ok(TableEntry::Target(u64::from(element), texture))
        }
    }
}

/// o12: the game's threads write the table between builds. The next build keeps the earlier
/// build's changes outside what was written, reads only that, and a change that was the same T#
/// as another becomes that one's own entry.
#[test]
fn the_next_build_reads_only_what_was_written_since() {
    let (key, guest) = (images(256), Guest::new(256 * 32));
    guest.put(AT + 3 * 32, &[1]);
    guest.put(AT + 4 * 32, &[1]);
    guest.put(AT + 200 * 32, &[2]);
    let tables = KeptTables::default();
    let never = |_: &[u32; 8]| false;
    let first = (tables.use_of(key, (&guest, (0, &never)), by_element())).expect("use");
    assert_eq!(elements(&first), [3, 4, 200]);
    assert!(matches!(first.changes[1].entry, TableEntry::As(3)));
    guest.reads();
    *guest.written.lock().expect("written") = Some(vec![(AT + 0x1000, 0x1000)]);
    guest.put(AT + 200 * 32, &[0]);
    guest.put(AT + 201 * 32, &[5]);
    let calls = RefCell::new(Vec::new());
    let mut made = by_element();
    let counted = |element, words| {
        calls.borrow_mut().push(element);
        made(element, words)
    };
    let second = (tables.use_of(key, (&guest, (0, &never)), counted)).expect("use");
    assert_eq!(elements(&second), [3, 4, 201]);
    assert_eq!(
        *calls.borrow(),
        [201],
        "only the written page is made again"
    );
    assert_eq!(guest.reads(), [(AT + 0x1000, 0x1000)]);
    assert!(matches!(second.changes[1].entry, TableEntry::Target(3, _)));
}

/// An element brought as pending (no budget left) is brought by a later use, though its words
/// and memory didn't change; once brought, it isn't again.
#[test]
fn a_pending_element_comes_in_a_later_use() {
    let (key, guest) = (images(64), Guest::new(64 * 32));
    guest.put(AT + 5 * 32, &[1]);
    guest.put(AT + 9 * 32, &[2]);
    let mut tables = KeptTables::default();
    let never = |_: &[u32; 8]| false;
    let later = |_, words: [u32; 8]| match words[0] {
        1 => Ok(TableEntry::Pending),
        _ => Ok(TableEntry::Null),
    };
    let first = (tables.use_of(key, (&guest, (0, &never)), later)).expect("use");
    assert_eq!(elements(&first), [5, 9]);
    tables.take(&first);
    *guest.unchanged.lock().expect("unchanged") = true;
    let now = |_, _| Ok(TableEntry::Null);
    let second = (tables.use_of(key, (&guest, (0, &never)), now)).expect("use");
    assert_eq!(elements(&second), [5]);
    assert_eq!(second.changes[0].words[0], 1);
    tables.take(&second);
    let third = (tables.use_of(key, (&guest, (0, &never)), now)).expect("use");
    assert_eq!(elements(&third), Vec::<u32>::new());
}
