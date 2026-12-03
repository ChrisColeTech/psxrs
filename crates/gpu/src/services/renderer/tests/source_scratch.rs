use super::{Memory, Sources};
use crate::{constants::PREPARE_SCRATCH_BYTES, model::Error};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

fn get(
    sources: &mut Sources<Vec<u8>>,
    memory: &Memory,
    address: u64,
    size: usize,
    made: &AtomicUsize,
) -> Result<Arc<Vec<u8>>, Error> {
    sources.get(address, memory, |memory| {
        made.fetch_add(1, Ordering::Relaxed);
        let mut bytes = vec![0; size];
        memory
            .read(address, &mut bytes)
            .map_err(|e| Error::Guest(e.to_string()))?;
        Ok(bytes)
    })
}

#[test]
fn prepare_comparison_scratch_reuses_warm_storage_and_checks_both_edges() {
    let memory = Memory(Mutex::new(vec![17; 4096]), AtomicUsize::new(0));
    let mut sources = Sources::new(4);
    let made = AtomicUsize::new(0);
    let original = get(&mut sources, &memory, 0, 4096, &made).expect("original");
    get(&mut sources, &memory, 0, 4096, &made).expect("warm");
    let storage = (sources.1.as_ptr(), sources.1.capacity());
    for _ in 0..1000 {
        assert!(Arc::ptr_eq(
            &original,
            &get(&mut sources, &memory, 0, 4096, &made).expect("same")
        ));
    }
    assert_eq!(made.load(Ordering::Relaxed), 1);
    assert_eq!(storage, (sources.1.as_ptr(), sources.1.capacity()));
    assert!(sources.1.is_empty());
    memory.change(0);
    let first = get(&mut sources, &memory, 0, 4096, &made).expect("first changed");
    assert!(!Arc::ptr_eq(&original, &first));
    memory.change(4095);
    let last = get(&mut sources, &memory, 0, 4096, &made).expect("last changed");
    assert!(!Arc::ptr_eq(&first, &last));
    assert_eq!(made.load(Ordering::Relaxed), 3);
}

#[test]
fn prepare_oversized_comparison_keeps_small_scratch_and_reads_the_last_byte() {
    let size = PREPARE_SCRATCH_BYTES + 1;
    let memory = Memory(Mutex::new(vec![19; size + 4096]), AtomicUsize::new(0));
    let mut sources = Sources::new(4);
    let made = AtomicUsize::new(0);
    get(&mut sources, &memory, 0, 16, &made).expect("small");
    get(&mut sources, &memory, 0, 16, &made).expect("warm small");
    let storage = (sources.1.as_ptr(), sources.1.capacity());
    let big = get(&mut sources, &memory, 4096, size, &made).expect("big");
    assert!(Arc::ptr_eq(
        &big,
        &get(&mut sources, &memory, 4096, size, &made).expect("big exact")
    ));
    assert_eq!(storage, (sources.1.as_ptr(), sources.1.capacity()));
    memory.change(4096 + size - 1);
    assert!(!Arc::ptr_eq(
        &big,
        &get(&mut sources, &memory, 4096, size, &made).expect("big changed")
    ));
    assert!(sources.1.capacity() <= PREPARE_SCRATCH_BYTES);
}
