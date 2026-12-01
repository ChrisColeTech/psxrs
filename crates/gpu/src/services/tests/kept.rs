#![allow(clippy::expect_used)]

use std::convert::Infallible;
use std::sync::Arc;

use super::{Kept, Shared};

/// The longest unused value goes first. One that a user still holds lives on.
#[test]
fn the_longest_unused_goes_at_the_limit() {
    let mut kept = Kept::new(2);
    let first = kept.add(1, "one");
    kept.add(2, "two");
    assert!(kept.get(&1).is_some(), "now used after the second");
    kept.add(3, "three");
    assert_eq!(kept.held.len(), 2);
    assert!(kept.get(&2).is_none());
    assert_eq!(kept.get(&1).as_deref(), Some(&"one"));
    kept.add(4, "four");
    kept.add(5, "five");
    assert!(kept.get(&1).is_none());
    assert_eq!((*first, Arc::strong_count(&first)), ("one", 1));
    let again = kept.add(5, "other");
    assert_eq!(kept.get(&5), Some(again));
}

/// A value is made once, and a failure is tried again.
#[test]
fn only_a_made_value_is_kept() {
    let mut kept: Kept<i32, i32> = Kept::new(4);
    assert_eq!(kept.get_or(1, |_| Err("no")), Err("no"));
    let made = kept.get_or(1, |key| Ok::<_, Infallible>(key + 1));
    assert_eq!(made, Ok(Arc::new(2)));
    let again = kept.get_or(1, |_| Err("it was kept"));
    assert_eq!(again, Ok(Arc::new(2)));
}

/// Equal contents are equal wherever they are, and equal hashes alone are not enough.
#[test]
fn shared_elements_are_compared_whole() {
    let (one, same) = (Shared::from(vec![1, 2, 3]), Shared::from(vec![1, 2, 3]));
    assert_eq!(one, same);
    assert_ne!(one, Shared::from(vec![1, 2, 4]));
    let mut collision = Shared::from(vec![1, 2, 4]);
    collision.hash = one.hash;
    assert_ne!(one, collision);
    let mut kept = Kept::new(4);
    kept.add(one.clone(), "one");
    assert!(kept.get(&collision).is_none());
    assert!(kept.get(&same).is_some());
}
