//! One image allocation's bounded views. The parent owns no cache: leases cannot form a cycle.
use super::view_key::ViewKey;
use crate::constants::objects as words;
use crate::model::Error;
use crate::services::kept::Kept;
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
    held: Mutex<Kept<ViewKey, ImageView>>,
    pub created: AtomicU64,
}
impl Views {
    #[cfg(test)]
    pub fn test_limit(&mut self, limit: usize) {
        self.held = Mutex::new(Kept::new(limit));
    }

    pub fn new(parent: Arc<dyn ViewDevice>) -> Self {
        Self::with_limit(parent, words::VIEWS_PER_IMAGE)
    }
    fn with_limit(parent: Arc<dyn ViewDevice>, limit: usize) -> Self {
        Self {
            parent,
            held: Mutex::new(Kept::new(limit)),
            created: AtomicU64::new(0),
        }
    }
    pub fn get(&self, key: ViewKey) -> Result<Arc<ImageView>, Error> {
        let mut held = self
            .held
            .lock()
            .map_err(|_| Error::Driver(words::VIEW_LOCK.into()))?;
        held.get_or(key, |key| {
            let handle = self.parent.create(key)?;
            self.created.fetch_add(1, Ordering::Relaxed);
            Ok(ImageView {
                handle,
                parent: self.parent.clone(),
            })
        })
    }
}

#[cfg(test)]
#[path = "tests/view_cache.rs"]
mod tests;
