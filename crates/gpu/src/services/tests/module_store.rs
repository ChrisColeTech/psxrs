use std::sync::Arc;

use super::*;
use crate::model::cache_record::key_of;

/// A cache folder of the test's own, empty.
fn cache(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("psxrs-store-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn counts(store: &ModuleStore) -> [u64; 4] {
    store.counts.each_ref().map(|it| it.load(Ordering::Relaxed))
}

const KIND: u32 = 1;

#[test]
fn a_miss_then_a_hit() {
    let folder = cache("hit");
    let store = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    let key = key_of(&[b"program"]);
    assert_eq!(store.fetch(KIND, key), None);
    store.keep(KIND, key, b"module words").unwrap();
    assert_eq!(store.fetch(KIND, key).unwrap(), b"module words");
    // Another opening of the same version finds it on disk.
    let again = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    assert_eq!(again.fetch(KIND, key).unwrap(), b"module words");
    assert_eq!(counts(&store), [1, 1, 0, 1]);
    // The run's line names refusals only when there were some: the harness reads the word
    // as a fault.
    let line = store.line();
    assert!(
        line.ends_with("1 records given, 1 not found, 1 kept"),
        "{line}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn another_key_kind_or_version_misses() {
    let folder = cache("keys");
    let store = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    let key = key_of(&[b"program", b"state 1"]);
    store.keep(KIND, key, b"words").unwrap();
    assert_eq!(store.fetch(KIND, key_of(&[b"program", b"state 2"])), None);
    assert_eq!(store.fetch(KIND + 1, key), None);
    let old = store.folder().to_path_buf();
    // A new translator: the old version's folder goes, and nothing of it is given.
    let newer = ModuleStore::open_versioned(&folder, [2; 32]).unwrap();
    assert!(!old.exists(), "the other version's folder is still there");
    assert_eq!(newer.fetch(KIND, key), None);
    // A record of another version, put in this version's folder by hand, is refused.
    let foreign = wrap(&store.record_name((KIND, key)), b"words");
    std::fs::write(newer.path((KIND, key)), foreign).unwrap();
    assert_eq!(newer.fetch(KIND, key), None);
    assert_eq!(counts(&newer)[2], 1, "the foreign record was not refused");
    assert!(newer.line().contains(", 1 refused, "), "{}", newer.line());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_corrupt_or_cut_record_is_refused_and_rebuilt() {
    let folder = cache("corrupt");
    let store = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    let key = key_of(&[b"program"]);
    store.keep(KIND, key, b"module words").unwrap();
    let path = store.path((KIND, key));
    let mut bytes = std::fs::read(&path).unwrap();
    *bytes.last_mut().unwrap() ^= 0x40;
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(store.fetch(KIND, key), None);
    std::fs::write(&path, &bytes[..bytes.len() - 3]).unwrap();
    assert_eq!(store.fetch(KIND, key), None);
    std::fs::write(&path, &bytes[..10]).unwrap();
    assert_eq!(store.fetch(KIND, key), None);
    assert!(store.records(KIND).is_empty());
    assert_eq!(counts(&store)[2], 4);
    // The caller builds again and keeps it: the new record replaces the bad one.
    store.keep(KIND, key, b"module words").unwrap();
    assert_eq!(store.fetch(KIND, key).unwrap(), b"module words");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn preloaded_records_are_given_once_without_the_disk() {
    let folder = cache("preload");
    let store = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    let (one, two) = (key_of(&[b"one"]), key_of(&[b"two"]));
    store.keep(KIND, one, b"1").unwrap();
    store.keep(KIND + 1, two, b"2").unwrap();
    let again = ModuleStore::open_versioned(&folder, [1; 32]).unwrap();
    assert_eq!(again.preload(&[KIND]), 1);
    std::fs::remove_file(again.path((KIND, one))).unwrap();
    assert_eq!(again.fetch(KIND, one).unwrap(), b"1");
    assert_eq!(again.fetch(KIND, one), None, "given twice from memory");
    assert_eq!(again.records(KIND + 1), [(two, b"2".to_vec())]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn writers_and_readers_at_once_never_see_half_a_record() {
    let folder = cache("race");
    let store = Arc::new(ModuleStore::open_versioned(&folder, [1; 32]).unwrap());
    let key = key_of(&[b"shared"]);
    let payload: Vec<u8> = (0..64 * 1024).map(|it| it as u8).collect();
    let threads: Vec<_> = (0..16)
        .map(|index| {
            let (store, payload) = (store.clone(), payload.clone());
            std::thread::spawn(move || {
                for _ in 0..20 {
                    match index % 2 {
                        0 => store.keep(KIND, key, &payload).unwrap(),
                        _ => {
                            let found = store.fetch(KIND, key);
                            assert!(found.is_none_or(|it| it == payload));
                        }
                    }
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|it| it.join().unwrap());
    assert_eq!(counts(&store)[2], 0, "a reader saw a torn record");
    assert_eq!(store.fetch(KIND, key).unwrap(), payload);
    let left = std::fs::read_dir(store.folder()).unwrap().count();
    assert_eq!(left, 1, "staged files were left behind");
    std::fs::remove_dir_all(folder).unwrap();
}
