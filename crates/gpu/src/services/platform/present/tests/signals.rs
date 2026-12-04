use super::*;
use ash::vk::Handle;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Default)]
struct State {
    next: u64,
    fail_at: Option<u64>,
    live: BTreeSet<u64>,
    pending: BTreeMap<u64, u64>,
    ready: BTreeSet<u64>,
    waited: Vec<u64>,
}

#[derive(Clone, Default)]
struct Fake(Rc<RefCell<State>>);

impl Fake {
    fn allocate(&self) -> Result<u64, Error> {
        let mut state = self.0.borrow_mut();
        state.next += 1;
        let next = state.next;
        if state.fail_at == Some(next) {
            return Err(Error::Driver("allocation failure".into()));
        }
        assert!(state.live.insert(next));
        Ok(next)
    }
    fn queued(&self, semaphore: vk::Semaphore, fence: vk::Fence) {
        let mut state = self.0.borrow_mut();
        assert!(
            !state
                .pending
                .values()
                .any(|&owner| owner == semaphore.as_raw()),
            "attempted to re-signal a semaphore still owned by presentation"
        );
        assert!(
            state
                .pending
                .insert(fence.as_raw(), semaphore.as_raw())
                .is_none()
        );
    }
    fn complete(&self, fence: vk::Fence) {
        self.0.borrow_mut().ready.insert(fence.as_raw());
    }
}

impl SyncDevice for Fake {
    fn semaphore(&self) -> Result<vk::Semaphore, Error> {
        self.allocate().map(vk::Semaphore::from_raw)
    }
    fn fence(&self) -> Result<vk::Fence, Error> {
        self.allocate().map(vk::Fence::from_raw)
    }
    fn wait(&self, fence: vk::Fence) -> Result<(), Error> {
        let mut state = self.0.borrow_mut();
        state.waited.push(fence.as_raw());
        if !state.ready.contains(&fence.as_raw()) {
            return Err(Error::Driver("not retired".into()));
        }
        state.pending.remove(&fence.as_raw());
        Ok(())
    }
    fn reset(&self, fence: vk::Fence) -> Result<(), Error> {
        assert!(self.0.borrow_mut().ready.remove(&fence.as_raw()));
        Ok(())
    }
    fn destroy_semaphore(&self, semaphore: vk::Semaphore) {
        let mut state = self.0.borrow_mut();
        assert!(
            !state
                .pending
                .values()
                .any(|&owner| owner == semaphore.as_raw())
        );
        if semaphore != vk::Semaphore::null() {
            assert!(state.live.remove(&semaphore.as_raw()));
        }
    }
    fn destroy_fence(&self, fence: vk::Fence) {
        let mut state = self.0.borrow_mut();
        assert!(!state.pending.contains_key(&fence.as_raw()));
        if fence != vk::Fence::null() {
            assert!(state.live.remove(&fence.as_raw()));
        }
    }
}

/// The acquired image's index, not CPU frame order, picks the semaphores, and an image's two
/// take turns: each is waited for only when it comes round again.
#[test]
fn acquired_image_order_not_cpu_frame_order_owns_the_signal() {
    let device = Fake::default();
    let mut signals = Signals::create(device.clone(), 3).unwrap();
    let mut seen: BTreeMap<usize, Vec<vk::Semaphore>> = BTreeMap::new();
    for index in [2, 0, 2, 1, 0, 1, 2] {
        let (semaphore, fence) = signals.image(index).unwrap();
        seen.entry(index).or_default().push(semaphore);
        device.queued(semaphore, fence);
        signals.queued(index);
        device.complete(fence);
    }
    assert_eq!(
        device.0.borrow().waited.len(),
        1,
        "only image 2's third present waited"
    );
    let two = &seen[&2];
    assert!(two[0] != two[1] && two[0] == two[2], "{two:?}");
    let all: BTreeSet<_> = seen.values().flatten().copied().collect();
    assert_eq!(all.len(), 6);
    drop(signals);
    assert!(device.0.borrow().live.is_empty());
}

#[test]
fn render_completion_cannot_release_present_ownership() {
    let device = Fake::default();
    let mut signals = Signals::create(device.clone(), 2).unwrap();
    let (first, fence) = signals.image(1).unwrap();
    device.queued(first, fence);
    signals.queued(1);
    let (second, other) = signals.image(1).unwrap();
    assert_ne!(
        first, second,
        "the next present takes the other semaphore, waiting for none"
    );
    device.queued(second, other);
    signals.queued(1);
    // A completed render is deliberately not a signal of the present fence.
    assert!(signals.image(1).is_err());
    assert!(device.0.borrow().pending.contains_key(&fence.as_raw()));
    assert!(signals.image(0).is_ok());
    device.complete(fence);
    assert_eq!(signals.image(1).unwrap().0, first);
    device.complete(other);
}

/// The acquire fence is retired at the next acquire: never reused while pending.
#[test]
fn an_acquisition_is_retired_before_the_next_one_reuses_it() {
    let device = Fake::default();
    let mut signals = Signals::create(device.clone(), 2).unwrap();
    let (semaphore, fence) = signals.acquire().unwrap();
    signals.acquired();
    assert!(
        device.0.borrow().waited.is_empty(),
        "no wait right after acquiring"
    );
    device.queued(semaphore, fence);
    assert!(signals.acquire().is_err(), "still pending: not reused");
    device.complete(fence);
    assert_eq!(signals.acquire().unwrap(), (semaphore, fence));
    assert_eq!(device.0.borrow().waited, [fence.as_raw(), fence.as_raw()]);
}

#[test]
fn every_partial_create_failure_frees_exactly_its_owned_handles() {
    for fail_at in 1..=14 {
        let device = Fake::default();
        device.0.borrow_mut().fail_at = Some(fail_at);
        assert!(Signals::create(device.clone(), 3).is_err());
        assert!(device.0.borrow().live.is_empty(), "allocation {fail_at}");
    }
}

#[test]
fn acquired_without_submission_waits_for_acquisition_before_destruction() {
    let device = Fake::default();
    let mut signals = Signals::create(device.clone(), 2).unwrap();
    let (semaphore, fence) = signals.acquire().unwrap();
    signals.acquired();
    device.queued(semaphore, fence);
    assert!(signals.drain().is_err());
    device.complete(fence);
    drop(signals);
    assert!(device.0.borrow().live.is_empty());
    assert_eq!(device.0.borrow().waited, [fence.as_raw(), fence.as_raw()]);
}
