#![allow(clippy::expect_used)]
use super::{ViewDevice, ViewKey, Views};
use crate::model::Error;
use ash::vk::{self, Handle};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, atomic::Ordering};

#[path = "view_policy.rs"]
mod policy;
#[path = "view_residents.rs"]
mod residents;

#[derive(Default)]
struct State {
    next: u64,
    views: HashMap<u64, u64>,
    events: Vec<(&'static str, u64)>,
    fail: bool,
}
struct Parent {
    identity: u64,
    state: Arc<Mutex<State>>,
}
impl ViewDevice for Parent {
    fn create(&self, key: &ViewKey) -> Result<vk::ImageView, Error> {
        // Every generation deliberately has the same raw image handle, unlike its ownership.
        assert_eq!(key.info(vk::Image::from_raw(9)).image.as_raw(), 9);
        let mut state = self.state.lock().expect("state");
        if std::mem::take(&mut state.fail) {
            return Err(Error::Driver("injected view create".into()));
        }
        state.next += 1;
        let id = state.next;
        state.views.insert(id, self.identity);
        Ok(vk::ImageView::from_raw(id))
    }
    fn destroy(&self, view: vk::ImageView) {
        let mut state = self.state.lock().expect("state");
        assert_eq!(state.views.remove(&view.as_raw()), Some(self.identity));
        state.events.push(("view", self.identity));
    }
}
impl Drop for Parent {
    fn drop(&mut self) {
        let mut state = self.state.lock().expect("state");
        assert!(
            !state.views.values().any(|id| *id == self.identity),
            "view outlived its parent"
        );
        state
            .events
            .extend([("image", self.identity), ("memory", self.identity)]);
    }
}
fn parent(identity: u64, state: &Arc<Mutex<State>>) -> Arc<Parent> {
    Arc::new(Parent {
        identity,
        state: state.clone(),
    })
}
fn key(layer: u32) -> ViewKey {
    ViewKey::new(
        vk::ImageViewType::TYPE_2D,
        vk::Format::R8G8B8A8_UNORM,
        vk::ComponentMapping::default(),
        vk::ImageAspectFlags::COLOR,
        (0, 1),
        (layer, 1),
    )
}

#[test]
fn view_cache_1000_hits_create_once_and_view_drops_before_parent() {
    let state = Arc::new(Mutex::new(State::default()));
    let allocation = parent(1, &state);
    let views = Views::new(allocation.clone());
    let first = views.get(key(0)).expect("view");
    for _ in 0..1000 {
        assert!(Arc::ptr_eq(&first, &views.get(key(0)).expect("hit")));
    }
    assert_eq!(views.created.load(Ordering::Relaxed), 1);
    drop((allocation, views));
    assert!(
        state.lock().expect("state").events.is_empty(),
        "draw retains view and image"
    );
    drop(first);
    assert_eq!(
        state.lock().expect("state").events,
        [("view", 1), ("image", 1), ("memory", 1)]
    );
}

#[test]
fn view_cache_1000_allocation_replacements_and_evictions_keep_old_leases() {
    let state = Arc::new(Mutex::new(State::default()));
    let original = Views::new(parent(1, &state));
    let old = original.get(key(0)).expect("old");
    drop(original);
    for generation in 2..=1001 {
        let views = Views::with_limit(parent(generation, &state), 1);
        let first = views.get(key(0)).expect("new allocation, same raw image");
        assert!(!Arc::ptr_eq(&first, &old));
        let second = views.get(key(1)).expect("eviction");
        assert_ne!(first.handle, second.handle);
        drop((views, second));
        assert!(
            state
                .lock()
                .expect("state")
                .views
                .contains_key(&first.handle.as_raw())
        );
        assert_eq!(old.handle.as_raw(), 1);
        drop(first);
        assert!(!state.lock().expect("state").events.contains(&("image", 1)));
    }
    drop(old);
    let state = state.lock().expect("state");
    assert_eq!(state.next, 2001);
    assert!(state.views.is_empty());
    assert_eq!(
        &state.events[state.events.len() - 3..],
        [("view", 1), ("image", 1), ("memory", 1)]
    );
}

#[test]
fn view_cache_capacity_errors_and_uncached_views_are_bounded() {
    let state = Arc::new(Mutex::new(State::default()));
    let views = Views::new(parent(1, &state));
    for layer in 0..33 {
        views.get(key(layer)).expect("view");
    }
    assert_eq!(state.lock().expect("state").views.len(), 32);
    state.lock().expect("state").fail = true;
    assert!(views.get(key(100)).is_err());
    assert_eq!(views.created.load(Ordering::Relaxed), 33);
    views.get(key(100)).expect("failure was not cached");
    assert_eq!(views.created.load(Ordering::Relaxed), 34);
    drop(views);
    assert!(state.lock().expect("state").views.is_empty());
    let uncached = Views::with_limit(parent(2, &state), 0);
    let a = uncached.get(key(0)).expect("a");
    let b = uncached.get(key(0)).expect("b");
    assert_ne!(a.handle, b.handle);
    drop((uncached, a, b));
    assert!(state.lock().expect("state").views.is_empty());
}
