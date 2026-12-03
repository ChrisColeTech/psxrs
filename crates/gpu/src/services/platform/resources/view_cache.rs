//! One image allocation's bounded views. The parent owns no cache: leases cannot form a cycle.
use super::view_key::ViewKey;
use crate::constants::objects as words;
use crate::model::Error;
use ash::vk;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

pub(super) trait ViewDevice: Send + Sync {
    fn create(&self, key: &ViewKey) -> Result<vk::ImageView, Error>;
    fn destroy(&self, view: vk::ImageView);
}

pub(in crate::services::platform) struct ImageView {
    pub handle: vk::ImageView,
    // The actual image/memory allocation, not the mutable Image controller or a guest address.
    parent: Arc<dyn ViewDevice>,
}
impl Drop for ImageView {
    fn drop(&mut self) {
        self.parent.destroy(self.handle);
        // parent drops AFTER this method, hence after view destruction.
    }
}

pub(super) struct Views {
    parent: Arc<dyn ViewDevice>,
    held: Mutex<Residents>,
    pub created: AtomicU64,
}

/// View-only LRU -> MRU order. The last-hit index is always the current final slot, so no
/// independent index/key/owner can survive eviction, vector movement or a cache reset.
struct Residents {
    entries: Vec<(ViewKey, Arc<ImageView>)>,
    limit: usize,
    #[cfg(test)]
    hot_checks: usize,
    #[cfg(test)]
    cold_checks: usize,
}
impl Residents {
    fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            limit,
            #[cfg(test)]
            hot_checks: 0,
            #[cfg(test)]
            cold_checks: 0,
        }
    }

    fn get(&mut self, key: &ViewKey) -> Option<Arc<ImageView>> {
        let last = self.entries.len().checked_sub(1)?;
        #[cfg(test)]
        {
            self.hot_checks += 1;
        }
        // Fetch this generation's resident under the mutex and compare EVERY key field.
        // It is already MRU: a hot hit needs neither hashing nor an LRU update.
        if self.entries[last].0 == *key {
            return Some(Arc::clone(&self.entries[last].1));
        }
        let found = self.entries[..last].iter().position(|(held, _)| {
            #[cfg(test)]
            {
                self.cold_checks += 1;
            }
            held == key
        })?;
        let entry = self.entries.remove(found);
        let view = Arc::clone(&entry.1);
        self.entries.push(entry);
        Some(view)
    }

    /// Called only after a miss and successful creation, while still holding the same mutex.
    fn keep(&mut self, key: ViewKey, view: &Arc<ImageView>) {
        if self.limit == 0 {
            return;
        }
        if self.entries.len() == self.limit {
            self.entries.remove(0);
        }
        self.entries.push((key, Arc::clone(view)));
    }
}

impl Views {
    #[cfg(test)]
    pub fn test_limit(&mut self, limit: usize) {
        self.held = Mutex::new(Residents::new(limit));
    }

    pub fn new(parent: Arc<dyn ViewDevice>) -> Self {
        Self::with_limit(parent, words::VIEWS_PER_IMAGE)
    }
    fn with_limit(parent: Arc<dyn ViewDevice>, limit: usize) -> Self {
        Self {
            parent,
            held: Mutex::new(Residents::new(limit)),
            created: AtomicU64::new(0),
        }
    }
    pub fn get(&self, key: ViewKey) -> Result<Arc<ImageView>, Error> {
        let mut held = self
            .held
            .lock()
            .map_err(|_| Error::Driver(words::VIEW_LOCK.into()))?;
        if let Some(view) = held.get(&key) {
            return Ok(view);
        }
        let handle = self.parent.create(&key)?;
        self.created.fetch_add(1, Ordering::Relaxed);
        let view = Arc::new(ImageView {
            handle,
            parent: self.parent.clone(),
        });
        held.keep(key, &view);
        Ok(view)
    }
}

#[cfg(test)]
#[path = "tests/view_cache.rs"]
mod tests;
