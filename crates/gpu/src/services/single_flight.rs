//! One build per key, however many threads ask at once: the first asker builds, the others
//! wait for its value. A build may be queued for a worker (`queue`, then `start`); an asker
//! that finds it still queued builds it itself, and the worker finds it taken. A failed build
//! keeps nothing: the next asker builds again and gets its own error. Finished values are kept
//! up to a limit, the longest unused going first; one being built is never dropped.

use std::hash::Hash;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use super::kept::KeyMap;

enum Slot<V> {
    Queued,
    Building,
    Ready(Arc<V>),
}

/// A slot, when it was last used, and whether its key is an asker's (see `adopt`).
struct Slots<K, V> {
    held: KeyMap<K, (Slot<V>, u64, bool)>,
    uses: u64,
}

pub(crate) struct Flight<K, V> {
    slots: Mutex<Slots<K, V>>,
    changed: Condvar,
    limit: usize,
}

/// What an asker found.
enum Found<V> {
    Ready(Arc<V>),
    Building,
    Free,
}

impl<K: Clone + Eq + Hash, V> Flight<K, V> {
    pub fn new(limit: usize) -> Self {
        Self {
            slots: Mutex::new(Slots {
                held: Default::default(),
                uses: 0,
            }),
            changed: Condvar::new(),
            limit,
        }
    }

    /// A build that failed elsewhere left nothing behind, so a poisoned lock's map is whole.
    fn lock(&self) -> MutexGuard<'_, Slots<K, V>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The first asker to find a key has its copy held from then on: a pipeline key read back
    /// from the store holds its own SPIR-V, compared word by word; a draw's compares by address.
    fn adopt(slots: &mut Slots<K, V>, key: &K) {
        if let Some((_, (_, _, false))) = slots.held.get_key_value(key)
            && let Some((_, (slot, used, _))) = slots.held.remove_entry(key)
        {
            slots.held.insert(key.clone(), (slot, used, true));
        }
    }

    fn found(slots: &mut Slots<K, V>, key: &K) -> Found<V> {
        Self::adopt(slots, key);
        slots.uses += 1;
        let uses = slots.uses;
        match slots.held.get_mut(key) {
            Some((Slot::Ready(value), used, _)) => {
                *used = uses;
                Found::Ready(Arc::clone(value))
            }
            Some((Slot::Building, ..)) => Found::Building,
            Some((Slot::Queued, ..)) | None => Found::Free,
        }
    }

    /// The finished value, without building or waiting.
    #[cfg(test)]
    pub fn ready(&self, key: &K) -> Option<Arc<V>> {
        match Self::found(&mut self.lock(), key) {
            Found::Ready(value) => Some(value),
            _ => None,
        }
    }

    /// Notes `key` as queued when nobody has it: true when the caller is to queue its build.
    pub fn queue(&self, key: K) -> bool {
        self.ready_or_queue(&key).1
    }

    /// One look ahead of a use: the finished value, counted as a use; else `key` is noted as
    /// queued when nobody has it, cloned only then (`true`: the caller is to queue its build).
    pub fn ready_or_queue(&self, key: &K) -> (Option<Arc<V>>, bool) {
        let mut slots = self.lock();
        if let Found::Ready(value) = Self::found(&mut slots, key) {
            return (Some(value), false);
        }
        if slots.held.contains_key(key) {
            return (None, false);
        }
        let uses = slots.uses;
        slots.held.insert(key.clone(), (Slot::Queued, uses, false));
        (None, true)
    }

    /// A worker takes a queued build: true when it is still queued, and the caller builds it
    /// now and ends it with `done` or `failed`.
    pub fn start(&self, key: &K) -> bool {
        let mut slots = self.lock();
        match slots.held.get_mut(key) {
            Some((slot @ Slot::Queued, ..)) => {
                *slot = Slot::Building;
                true
            }
            _ => false,
        }
    }

    /// Ends the caller's build with its value, and wakes those waiting for it.
    pub fn done(&self, key: K, value: V) -> Arc<V> {
        self.keep(&mut self.lock(), key, value)
    }

    /// Ends the caller's build with nothing; a waiter then builds it itself.
    pub fn failed(&self, key: &K) {
        self.forget(key);
    }

    /// Drops whatever is held for `key`: the next asker builds it.
    pub fn forget(&self, key: &K) {
        self.lock().held.remove(key);
        self.changed.notify_all();
    }

    /// Whether anything is held for `key`: finished, being built or queued.
    pub fn holds(&self, key: &K) -> bool {
        self.lock().held.contains_key(key)
    }

    fn keep(&self, slots: &mut Slots<K, V>, key: K, value: V) -> Arc<V> {
        slots.uses += 1;
        let value = Arc::new(value);
        // An existing entry keeps its key (and whether that is an asker's).
        let adopted = slots.held.get(&key).is_some_and(|it| it.2);
        let ready = (Slot::Ready(Arc::clone(&value)), slots.uses, adopted);
        slots.held.insert(key, ready);
        while slots.held.len() > self.limit {
            let ready = slots
                .held
                .iter()
                .filter(|(_, (it, ..))| matches!(it, Slot::Ready(_)));
            let Some(oldest) = ready
                .min_by_key(|(_, (_, used, _))| *used)
                .map(|it| it.0.clone())
            else {
                break;
            };
            slots.held.remove(&oldest);
        }
        self.changed.notify_all();
        value
    }

    /// The value: a finished one at once, one being built once it is (waiting meanwhile), and
    /// otherwise the one `build` makes here. The flag says whether this call built it.
    pub fn get_or_build<E>(
        &self,
        key: &K,
        build: impl FnOnce(&K) -> Result<V, E>,
    ) -> Result<(Arc<V>, bool), E> {
        let mut slots = self.lock();
        loop {
            match Self::found(&mut slots, key) {
                Found::Ready(value) => return Ok((value, false)),
                Found::Building => {
                    slots = self
                        .changed
                        .wait(slots)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                Found::Free => break,
            }
        }
        let uses = slots.uses;
        slots.held.insert(key.clone(), (Slot::Building, uses, true));
        drop(slots);
        match build(key) {
            Ok(value) => Ok((self.done(key.clone(), value), true)),
            Err(error) => {
                self.failed(key);
                Err(error)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/single_flight.rs"]
mod tests;
