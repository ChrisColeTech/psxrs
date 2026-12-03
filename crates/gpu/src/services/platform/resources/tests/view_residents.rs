use super::{State, ViewKey, Views, key, parent};
use ash::vk;
use std::sync::{Arc, Barrier, Mutex, atomic::Ordering};

fn counts(views: &Views) -> (usize, usize, usize) {
    let held = views.held.lock().expect("cache");
    (held.hot_checks, held.cold_checks, held.entries.len())
}

#[test]
fn view_residents_hot_hits_compare_once_and_cold_hits_become_mru() {
    let state = Arc::new(Mutex::new(State::default()));
    let views = Views::new(parent(1, &state));
    let owners: Vec<_> = (0..32).map(|i| views.get(key(i)).expect("warm")).collect();
    let before = counts(&views);
    for _ in 0..1000 {
        assert!(Arc::ptr_eq(&owners[31], &views.get(key(31)).expect("hot")));
    }
    assert_eq!(counts(&views), (before.0 + 1000, before.1, 32));
    assert_eq!(views.created.load(Ordering::Relaxed), 32);
    assert!(Arc::ptr_eq(&owners[0], &views.get(key(0)).expect("cold")));
    assert_eq!(counts(&views), (before.0 + 1001, before.1 + 1, 32));
    assert!(Arc::ptr_eq(
        &owners[0],
        &views.get(key(0)).expect("now hot")
    ));
    assert_eq!(counts(&views), (before.0 + 1002, before.1 + 1, 32));
    views
        .get(key(32))
        .expect("evicts LRU key 1, not promoted key 0");
    assert!(Arc::ptr_eq(
        &owners[0],
        &views.get(key(0)).expect("still resident")
    ));
    assert!(!Arc::ptr_eq(
        &owners[1],
        &views.get(key(1)).expect("evicted")
    ));
    assert_eq!(views.created.load(Ordering::Relaxed), 34);
    assert_eq!(counts(&views).2, 32);
}

#[test]
fn view_residents_last_slot_compares_every_full_key_field() {
    let mutations: [fn(&mut ViewKey); 12] = [
        |k| k.flags = vk::ImageViewCreateFlags::from_raw(1),
        |k| k.kind = vk::ImageViewType::TYPE_2D_ARRAY,
        |k| k.format = vk::Format::R8G8B8A8_SRGB,
        |k| k.channels[0] = vk::ComponentSwizzle::R,
        |k| k.channels[1] = vk::ComponentSwizzle::G,
        |k| k.channels[2] = vk::ComponentSwizzle::B,
        |k| k.channels[3] = vk::ComponentSwizzle::A,
        |k| k.aspect = vk::ImageAspectFlags::DEPTH,
        |k| k.levels[0] = 1,
        |k| k.levels[1] = 2,
        |k| k.layers[0] = 1,
        |k| k.layers[1] = 2,
    ];
    for mutate in mutations {
        let state = Arc::new(Mutex::new(State::default()));
        let views = Views::with_limit(parent(1, &state), 1);
        let original = views.get(key(0)).expect("original");
        let mut other = key(0);
        mutate(&mut other);
        let changed = views.get(other).expect("changed field must miss");
        assert!(!Arc::ptr_eq(&original, &changed));
        assert!(Arc::ptr_eq(&changed, &views.get(other).expect("hit")));
        let next = views.get(key(0)).expect("same slot, new generation");
        assert!(!Arc::ptr_eq(&original, &next));
        assert_eq!(views.created.load(Ordering::Relaxed), 3);
        assert_eq!(counts(&views), (3, 0, 1));
        drop(views);
        assert!(state.lock().expect("state").events.is_empty());
        drop((original, changed, next));
        assert_eq!(state.lock().expect("state").events.len(), 5);
    }
}

#[test]
fn view_residents_reset_zero_one_and_failed_miss_keep_old_leases_and_lru() {
    let state = Arc::new(Mutex::new(State::default()));
    let mut views = Views::with_limit(parent(1, &state), 2);
    let a = views.get(key(0)).expect("a");
    let b = views.get(key(1)).expect("b");
    assert!(Arc::ptr_eq(&a, &views.get(key(0)).expect("promote a")));
    state.lock().expect("state").fail = true;
    assert!(views.get(key(2)).is_err());
    assert_eq!(views.created.load(Ordering::Relaxed), 2);
    assert!(Arc::ptr_eq(
        &a,
        &views.get(key(0)).expect("failed miss left MRU intact")
    ));
    views.get(key(2)).expect("evict b");
    assert!(Arc::ptr_eq(&a, &views.get(key(0)).expect("a survives")));
    assert!(!Arc::ptr_eq(&b, &views.get(key(1)).expect("b was LRU")));
    views.test_limit(0);
    let c = views.get(key(0)).expect("uncached");
    let d = views.get(key(0)).expect("another uncached owner");
    assert!(!Arc::ptr_eq(&c, &d));
    assert_eq!(counts(&views), (0, 0, 0));
    views.test_limit(1);
    let e = views.get(key(0)).expect("new slot");
    assert!(!Arc::ptr_eq(&a, &e));
    let f = views.get(key(1)).expect("replace slot");
    assert!(Arc::ptr_eq(
        &f,
        &views.get(key(1)).expect("replacement hit")
    ));
    assert!(!Arc::ptr_eq(
        &e,
        &views.get(key(0)).expect("replaced old generation")
    ));
    drop(views);
    assert!(!state.lock().expect("state").events.contains(&("image", 1)));
    drop((a, b, c, d, e, f));
    let state = state.lock().expect("state");
    assert!(state.views.is_empty());
    assert_eq!(
        &state.events[state.events.len() - 2..],
        &[("image", 1), ("memory", 1)]
    );
}

#[test]
fn view_residents_concurrent_same_key_has_one_current_owner_and_parent() {
    let state = Arc::new(Mutex::new(State::default()));
    let views = Views::new(parent(1, &state));
    let start = Barrier::new(8);
    let owners = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    let first = views.get(key(0)).expect("concurrent first use");
                    for _ in 0..100 {
                        assert!(Arc::ptr_eq(
                            &first,
                            &views.get(key(0)).expect("concurrent hit")
                        ));
                    }
                    first
                })
            })
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().expect("joined"))
            .collect::<Vec<_>>()
    });
    assert!(owners.iter().all(|owner| Arc::ptr_eq(owner, &owners[0])));
    assert_eq!(views.created.load(Ordering::Relaxed), 1);
    assert_eq!(counts(&views), (807, 0, 1));
    drop(views);
    assert!(state.lock().expect("state").events.is_empty());
    drop(owners);
    assert_eq!(
        state.lock().expect("state").events,
        [("view", 1), ("image", 1), ("memory", 1)]
    );
}
