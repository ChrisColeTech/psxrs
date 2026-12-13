//! Exact Draw recency without a map walk. The address index holds only live slots.
//! From `oldest`, following `next` visits each slot once in increasing recency.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Kind;
use crate::constants::prepare::DRAW_LRU_ENV;
use crate::services::kept::{Kept, KeyMap};

type Observer<'a> = &'a mut dyn FnMut(&u64, Duration);

pub(super) enum Store<V> {
    Scan(Kept<u64, V>),
    Indexed(Ring<V>),
}

impl<V> Store<V> {
    pub(super) fn configured(limit: usize, kind: &Kind) -> Self {
        let setting = std::env::var(DRAW_LRU_ENV).ok();
        Self::select(limit, kind, setting.as_deref())
    }

    pub(super) fn select(limit: usize, kind: &Kind, setting: Option<&str>) -> Self {
        if matches!(kind, Kind::Draw) && setting == Some("1") {
            Self::Indexed(Ring {
                index: KeyMap::with_capacity_and_hasher(limit, Default::default()),
                slots: Vec::with_capacity(limit),
                oldest: 0,
                limit,
            })
        } else {
            Self::Scan(Kept::new(limit))
        }
    }

    pub(super) fn get(&mut self, key: &u64) -> Option<Arc<V>> {
        match self {
            Self::Scan(map) => map.get(key),
            Self::Indexed(ring) => {
                let slot = *ring.index.get(key)?;
                // Refresh even when subsequent validation and remake both fail.
                ring.refresh(slot);
                Some(Arc::clone(&ring.slots[slot].value))
            }
        }
    }

    pub(super) fn add_observed(
        &mut self,
        key: u64,
        value: V,
        observe: Option<Observer<'_>>,
    ) -> Arc<V> {
        match self {
            Self::Scan(map) => map.add_observed(key, value, observe),
            Self::Indexed(ring) => {
                let result = Arc::new(value);
                ring.put(key, Arc::clone(&result), observe);
                result
            }
        }
    }
}

struct Slot<V> {
    key: u64,
    value: Arc<V>,
    prev: usize,
    next: usize,
}

pub(super) struct Ring<V> {
    index: KeyMap<u64, usize>,
    slots: Vec<Slot<V>>,
    oldest: usize,
    limit: usize,
}

impl<V> Ring<V> {
    fn refresh(&mut self, slot: usize) {
        let next = self.slots[slot].next;
        if next == self.oldest {
            return; // Already newest, including a singleton.
        }
        if slot == self.oldest {
            self.oldest = next;
            return;
        }
        let prev = self.slots[slot].prev;
        self.slots[prev].next = next;
        self.slots[next].prev = prev;
        self.append(slot);
    }

    fn append(&mut self, slot: usize) {
        let newest = self.slots[self.oldest].prev;
        self.slots[slot].prev = newest;
        self.slots[slot].next = self.oldest;
        self.slots[newest].next = slot;
        self.slots[self.oldest].prev = slot;
    }

    fn put(&mut self, key: u64, mut value: Arc<V>, observe: Option<Observer<'_>>) {
        if let Some(&slot) = self.index.get(&key) {
            self.refresh(slot);
            self.slots[slot].value = value;
        } else if self.slots.len() < self.limit {
            let slot = self.slots.len();
            self.index.insert(key, slot);
            self.slots.push(Slot {
                key,
                value,
                prev: slot,
                next: slot,
            });
            self.append(slot);
        } else {
            // Charge selection AND recycling to the observer, not just reading
            // the head. Keep destruction of the old value outside that timer.
            let start = observe.as_ref().map(|_| Instant::now());
            let victim = if self.limit == 0 {
                key
            } else {
                let slot = &mut self.slots[self.oldest];
                let victim = std::mem::replace(&mut slot.key, key);
                self.index.remove(&victim);
                self.index.insert(key, self.oldest);
                self.oldest = slot.next;
                std::mem::swap(&mut slot.value, &mut value);
                victim
            };
            if let (Some(report), Some(start)) = (observe, start) {
                report(&victim, start.elapsed());
            }
        }
    }
}

#[cfg(all(test, not(debug_assertions)))]
#[path = "tests/draw_lru_cost.rs"]
mod cost;
#[cfg(test)]
#[path = "tests/draw_lru.rs"]
mod tests;
