//! Differential policy/ownership oracle using the prior, unmodified Kept-backed path.
use super::super::ImageView;
use super::{State, ViewDevice, ViewKey, Views, key, parent};
use crate::{model::Error, services::kept::Kept};
use ash::vk::Handle;
use std::sync::{Arc, Mutex};

struct Previous {
    parent: Arc<dyn ViewDevice>,
    held: Mutex<Kept<ViewKey, ImageView>>,
}
impl Previous {
    fn new(parent: Arc<dyn ViewDevice>, limit: usize) -> Self {
        Self {
            parent,
            held: Mutex::new(Kept::new(limit)),
        }
    }
    fn get(&self, key: ViewKey) -> Result<Arc<ImageView>, Error> {
        self.held
            .lock()
            .expect("previous cache")
            .get_or(key, |key| {
                Ok(ImageView {
                    handle: self.parent.create(key)?,
                    parent: self.parent.clone(),
                })
            })
    }
}

#[test]
fn view_residents_match_previous_lru_failures_and_live_owners_over_8000_steps() {
    for limit in [0, 1, 2, 32] {
        let old_state = Arc::new(Mutex::new(State::default()));
        let new_state = Arc::new(Mutex::new(State::default()));
        let old = Previous::new(parent(1, &old_state), limit);
        let new = Views::with_limit(parent(1, &new_state), limit);
        let mut leases = Vec::new();
        for step in 0..2000 {
            let fail = step % 53 == 0;
            let layer = if fail {
                1_000_000 + step
            } else {
                match step % 7 {
                    0 | 1 => 0,
                    2 => 31,
                    3 => 1,
                    _ => (step * 17) % 37,
                }
            };
            old_state.lock().expect("old state").fail = fail;
            new_state.lock().expect("new state").fail = fail;
            match (old.get(key(layer)), new.get(key(layer))) {
                (Ok(a), Ok(b)) => {
                    assert!(!fail);
                    assert_eq!(
                        a.handle.as_raw(),
                        b.handle.as_raw(),
                        "limit {limit} step {step}"
                    );
                    if step % 17 == 0 {
                        leases.push((a, b));
                        if leases.len() > 4 {
                            leases.remove(0);
                        }
                    }
                }
                (Err(_), Err(_)) => assert!(fail),
                _ => panic!("different outcome, limit {limit} step {step}"),
            }
            let a = old_state.lock().expect("old state");
            let b = new_state.lock().expect("new state");
            assert_eq!(a.next, b.next, "same actual successful create count");
            assert_eq!(a.views, b.views, "same live handles after eviction/drop");
            assert!(new.held.lock().expect("new cache").entries.len() <= limit);
        }
        drop((old, new));
        assert_eq!(
            old_state.lock().expect("old").views,
            new_state.lock().expect("new").views
        );
        drop(leases);
        for state in [old_state, new_state] {
            let state = state.lock().expect("state");
            assert!(state.views.is_empty());
            assert_eq!(state.events.len(), state.next as usize + 2);
            assert_eq!(
                &state.events[state.events.len() - 2..],
                &[("image", 1), ("memory", 1)]
            );
        }
    }
}

#[test]
#[ignore = "CPU-only microcomparison; explicitly selected, no Vulkan calls"]
fn view_residents_cpu_hit_microcomparison() {
    use std::hint::black_box;
    use std::time::{Duration, Instant};
    let old_state = Arc::new(Mutex::new(State::default()));
    let new_state = Arc::new(Mutex::new(State::default()));
    let old = Previous::new(parent(1, &old_state), 32);
    let new = Views::with_limit(parent(1, &new_state), 32);
    for layer in 0..32 {
        old.get(key(layer)).expect("warm old");
        new.get(key(layer)).expect("warm new");
    }
    // Fixed 250 ms sampling per arm, checked every 1,000 gets: well below the 5 s/arm grant.
    // Includes the same uncontended mutex and one returned/dropped Arc in both paths.
    let measure = |label, get: &dyn Fn(ViewKey) -> Arc<ImageView>| {
        let started = Instant::now();
        let mut calls = 0u64;
        while started.elapsed() < Duration::from_millis(250) {
            for _ in 0..1000 {
                black_box(get(black_box(key(31))));
            }
            calls += 1000;
        }
        let elapsed = started.elapsed();
        println!(
            "{label}: {calls} gets in {elapsed:?}, {:.2} ns/get",
            elapsed.as_nanos() as f64 / calls as f64
        );
    };
    measure("previous HashMap", &|key| old.get(key).expect("old hit"));
    measure("resident last slot", &|key| new.get(key).expect("new hit"));
    assert_eq!(old_state.lock().expect("old").next, 32);
    assert_eq!(new_state.lock().expect("new").next, 32);
}
