//! CPU-only: when the device's copies of kept streams let go of the ones nothing else holds.

use std::collections::HashMap;
use std::sync::Arc;

use super::{cost, next_at, unheld};
use crate::constants::STREAM_PRUNE_LEAST;

fn keys(held: &HashMap<usize, Arc<[u8]>>) -> Vec<usize> {
    let mut keys = unheld(held.iter().map(|(key, bytes)| (*key, bytes)));
    keys.sort_unstable();
    keys
}

#[test]
fn only_copies_whose_bytes_nothing_else_holds_are_let_go() {
    let kept: Arc<[u8]> = vec![1; 8].into();
    let held = HashMap::from([(1, Arc::clone(&kept)), (2, vec![2; 8].into())]);
    assert_eq!(keys(&held), [2]);
    drop(kept);
    assert_eq!(keys(&held), [1, 2]);
}

#[test]
fn a_copy_costs_its_room_and_the_host_bytes_it_pins() {
    let bytes: Arc<[u8]> = vec![0; 100].into();
    assert_eq!(cost(&bytes, 112), 212);
}

#[test]
fn the_next_let_go_waits_for_the_count_to_double() {
    assert_eq!(next_at(0), STREAM_PRUNE_LEAST);
    assert_eq!(next_at(STREAM_PRUNE_LEAST), 2 * STREAM_PRUNE_LEAST);
    assert_eq!(next_at(usize::MAX), usize::MAX);
}

/// The renderer replaces the bytes of each kept range with a new `Arc` every frame; the copies
/// of the old ones stay at most `STREAM_PRUNE_LEAST`, however long the session.
#[test]
fn a_session_of_replaced_streams_stays_bounded() {
    let mut held: HashMap<usize, Arc<[u8]>> = HashMap::new();
    let (mut prune_at, mut most) = (next_at(0), 0);
    let mut live: Vec<Arc<[u8]>> = Vec::new();
    for frame in 0..2000_u32 {
        live.clear();
        live.extend((0..8_u8).map(|range| vec![range ^ frame as u8; 16].into()));
        for bytes in &live {
            held.insert(Arc::as_ptr(bytes).cast::<u8>() as usize, Arc::clone(bytes));
            if held.len() >= prune_at {
                for key in keys(&held) {
                    held.remove(&key);
                }
                prune_at = next_at(held.len());
            }
            most = most.max(held.len());
        }
    }
    assert!(most <= STREAM_PRUNE_LEAST, "{most} copies held at most");
    assert!(live.iter().all(|bytes| {
        let key = Arc::as_ptr(bytes).cast::<u8>() as usize;
        held.contains_key(&key)
    }));
}
