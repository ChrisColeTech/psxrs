//! What is kept between draws: values by their whole key, up to a limit, and the shared bytes
//! and words that keys are made of. A hash only finds an entry. Two keys are equal only when
//! everything in them is, so a hash collision can't give a draw another draw's value.

use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;
use std::time::{Duration, Instant};

// Here, not beside it: tests outside the crate take this file alone by its path.
#[path = "key_hash.rs"]
mod key_hash;
use key_hash::Folded;
pub(crate) use key_hash::KeyMap;

type Eviction<'a, K> = &'a mut dyn FnMut(&K, Duration);

/// Elements that are shared, not copied, with their hash worked out once.
#[derive(Clone, Debug)]
pub(crate) struct Shared<T> {
    values: Arc<[T]>,
    hash: u64,
}

impl<T: Hash> From<Vec<T>> for Shared<T> {
    fn from(values: Vec<T>) -> Self {
        let mut hasher = Folded::default();
        values.hash(&mut hasher);
        Self {
            values: values.into(),
            hash: hasher.finish(),
        }
    }
}

impl<T> Deref for Shared<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.values
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        let same = Arc::ptr_eq(&self.values, &other.values);
        same || (self.hash == other.hash && self.values == other.values)
    }
}

impl<T: Eq> Eq for Shared<T> {}

impl<T> Hash for Shared<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// Values by key. When there are more than the limit, the longest unused goes. Its users
/// share it, so it lives until the last of them is done.
pub(crate) struct Kept<K, V> {
    held: KeyMap<K, (Arc<V>, u64)>,
    uses: u64,
    limit: usize,
}

impl<K: Clone + Eq + Hash, V> Kept<K, V> {
    pub fn new(limit: usize) -> Self {
        Self {
            held: KeyMap::default(),
            uses: 0,
            limit,
        }
    }

    pub fn get(&mut self, key: &K) -> Option<Arc<V>> {
        self.uses += 1;
        let (value, used) = self.held.get_mut(key)?;
        *used = self.uses;
        Some(Arc::clone(value))
    }

    /// Keeps the value, in place of any other under its key.
    pub fn add(&mut self, key: K, value: V) -> Arc<V> {
        self.add_observed(key, value, None)
    }

    /// Optionally report the actual victim and just the oldest-entry search, before removal.
    #[inline]
    pub fn add_observed(
        &mut self,
        key: K,
        value: V,
        mut observe: Option<Eviction<'_, K>>,
    ) -> Arc<V> {
        self.uses += 1;
        let value = Arc::new(value);
        self.held.insert(key, (Arc::clone(&value), self.uses));
        while self.held.len() > self.limit {
            let start = observe.as_ref().map(|_| Instant::now());
            let oldest = self.held.iter().min_by_key(|(_, (_, used))| *used);
            if let (Some(report), Some(start), Some((key, _))) = (&mut observe, start, oldest) {
                report(key, start.elapsed());
            }
            let Some(key) = oldest.map(|(key, _)| key.clone()) else {
                break;
            };
            self.held.remove(&key);
        }
        value
    }

    /// The kept value, or the one that `make` makes from the key. A failure keeps nothing.
    pub fn get_or<E>(
        &mut self,
        key: K,
        make: impl FnOnce(&K) -> Result<V, E>,
    ) -> Result<Arc<V>, E> {
        match self.get(&key) {
            Some(value) => Ok(value),
            None => {
                let value = make(&key)?;
                Ok(self.add(key, value))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/kept.rs"]
mod tests;
