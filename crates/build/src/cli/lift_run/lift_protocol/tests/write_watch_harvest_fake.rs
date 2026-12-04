//! A tracking block in memory for the harvest tests: it logs what is done to it, in order, and
//! checks that bits and protections change only under their stripe's lock.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

use super::super::Block;
use crate::constants::track::STRIPE_PAGES;

pub(super) const BASE: u64 = 0x1000_0000;

#[derive(Default)]
pub(super) struct Fake(Mutex<State>);

#[derive(Default)]
pub(super) struct State {
    pub(super) armed: HashSet<u64>,
    pub(super) plain: HashSet<u64>,
    /// Pages whose protection the system refuses.
    pub(super) refused: HashSet<u64>,
    pub(super) held: HashSet<u64>,
    pub(super) stuck: bool,
    pub(super) log: Vec<String>,
}

impl Fake {
    pub(super) fn plain(pages: impl IntoIterator<Item = u64>) -> Self {
        let plain = pages.into_iter().collect();
        Self(Mutex::new(State {
            plain,
            ..State::default()
        }))
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }
}

impl Block for Fake {
    fn ready(&self) -> bool {
        true
    }
    fn faults(&self) -> u64 {
        unreachable!("the policy never reads the fault count")
    }
    fn lock(&self, stripe: u64) -> bool {
        let mut state = self.state();
        let taken = state.held.insert(stripe);
        assert!(taken || state.stuck, "stripe {stripe} taken twice");
        !state.stuck
    }
    fn unlock(&self, stripe: u64) {
        let held = self.state().held.remove(&stripe);
        assert!(held, "stripe {stripe} not held");
    }
    fn armed(&self, page: u64) -> bool {
        self.state().armed.contains(&page)
    }
    fn armed_word(&self, word: u64) -> u64 {
        let state = self.state();
        (0..64)
            .filter(|bit| state.armed.contains(&(word * 64 + bit)))
            .fold(0, |all, bit| all | 1 << bit)
    }
    fn plain(&self, page: u64) -> bool {
        self.state().plain.contains(&page)
    }
    fn set_armed(&self, page: u64, on: bool) {
        let mut state = self.state();
        let held = state.held.contains(&(page / STRIPE_PAGES));
        assert!(held, "bits change under the lock");
        state.log.push(format!("armed {page} {on}"));
        match on {
            true => state.armed.insert(page),
            false => state.armed.remove(&page),
        };
    }
    fn set_plain(&self, page: u64, on: bool) {
        let mut state = self.state();
        match on {
            true => state.plain.insert(page),
            false => state.plain.remove(&page),
        };
    }
    fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool {
        let mut state = self.state();
        assert_eq!(base, BASE);
        let held = state.held.contains(&(page / STRIPE_PAGES));
        assert!(held, "protection changes under the lock");
        state.log.push(format!("protect {page}+{count} {writable}"));
        !(page..page + count).any(|page| state.refused.contains(&page))
    }
}
