#![allow(clippy::expect_used)]
use super::{SamplerDevice, SamplerKey, SamplerSpec, Samplers};
use crate::model::Error;
use ash::vk::{self, Handle};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct State {
    created: u64,
    destroyed: Vec<u64>,
    fail: bool,
}
#[derive(Default)]
struct Device(Mutex<State>);
impl SamplerDevice for Device {
    fn create(&self, _: &SamplerKey) -> Result<vk::Sampler, Error> {
        let mut state = self.0.lock().expect("state");
        if std::mem::take(&mut state.fail) {
            return Err(Error::Driver("injected create".into()));
        }
        state.created += 1;
        Ok(vk::Sampler::from_raw(state.created))
    }
    fn destroy(&self, handle: vk::Sampler) {
        let mut state = self.0.lock().expect("state");
        assert!(
            !state.destroyed.contains(&handle.as_raw()),
            "destroyed once"
        );
        state.destroyed.push(handle.as_raw());
    }
}
fn spec(bias: f32) -> SamplerSpec {
    SamplerSpec {
        magnify: vk::Filter::LINEAR,
        minify: vk::Filter::NEAREST,
        mip: vk::SamplerMipmapMode::NEAREST,
        address: [vk::SamplerAddressMode::CLAMP_TO_EDGE; 3],
        levels: [0.0, 1.0],
        bias,
        anisotropy: None,
        border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
    }
}

#[test]
fn sampler_cache_1000_hits_create_once_and_keep_draw_owner_after_cache_drop() {
    let device = Arc::new(Device::default());
    let mut cache = Samplers::with_device(device.clone(), None, 1024);
    let first = cache.get(&spec(0.0)).expect("first");
    for _ in 0..1000 {
        assert!(Arc::ptr_eq(&first, &cache.get(&spec(0.0)).expect("hit")));
    }
    assert_eq!(cache.created, 1);
    drop(cache);
    assert!(device.0.lock().expect("state").destroyed.is_empty());
    drop(first);
    assert_eq!(device.0.lock().expect("state").destroyed, [1]);
}

#[test]
fn sampler_cache_1000_evictions_never_change_or_destroy_the_old_lease() {
    let device = Arc::new(Device::default());
    let mut cache = Samplers::with_device(device.clone(), None, 1);
    let first = cache.get(&spec(0.0)).expect("first");
    for index in 1..=1000 {
        let next = cache.get(&spec(index as f32)).expect("new key");
        assert_ne!(first.handle, next.handle);
        assert_eq!(first.handle.as_raw(), 1);
        assert!(!device.0.lock().expect("state").destroyed.contains(&1));
    }
    assert_eq!(cache.created, 1001);
    drop(cache);
    assert_eq!(device.0.lock().expect("state").destroyed.len(), 1000);
    drop(first);
    assert_eq!(device.0.lock().expect("state").destroyed.len(), 1001);
}

#[test]
fn sampler_cache_capacity_failure_and_uncached_zero_capacity() {
    let device = Arc::new(Device::default());
    let mut cache = Samplers::with_device(device.clone(), None, 1024);
    for index in 0..1025 {
        cache.get(&spec(index as f32)).expect("key");
    }
    assert_eq!(device.0.lock().expect("state").destroyed.len(), 1);
    let before = cache.created;
    device.0.lock().expect("state").fail = true;
    assert!(cache.get(&spec(2000.0)).is_err());
    assert_eq!(cache.created, before);
    cache.get(&spec(2000.0)).expect("not a failed cache entry");
    assert_eq!(cache.created, before + 1);
    let mut uncached = Samplers::with_device(device.clone(), None, 0);
    let a = uncached.get(&spec(0.0)).expect("a");
    let b = uncached.get(&spec(0.0)).expect("b");
    assert_ne!(a.handle, b.handle);
}

#[test]
fn sampler_cache_is_device_scoped_and_quarantine_keeps_new_owners() {
    use crate::services::platform::render::retirement::{Retained, Retention};
    let first = Arc::new(Device::default());
    let second = Arc::new(Device::default());
    let mut a = Samplers::with_device(first.clone(), None, 1);
    let mut b = Samplers::with_device(second.clone(), None, 1);
    let sa = a.get(&spec(0.0)).expect("a");
    let sb = b.get(&spec(0.0)).expect("b");
    assert!(
        !Arc::ptr_eq(&sa, &sb),
        "even reused raw handles are separate device owners"
    );
    let retention = Retention::default();
    let draw = Retained::new(vec![sa], &retention);
    retention.quarantine();
    drop((draw, a));
    assert!(first.0.lock().expect("state").destroyed.is_empty());
    drop((sb, b));
    assert_eq!(second.0.lock().expect("state").destroyed, [1]);
}
