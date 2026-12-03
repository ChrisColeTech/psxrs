#![allow(clippy::expect_used)]
use super::{Plan, Scratch};
use os::{GuestAccess, RegistryError};
use shader::WordPath;
use std::{ops::Range, sync::Mutex};
#[path = "read_edges.rs"]
mod edges;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    reads: Mutex<Vec<(u64, usize)>>,
    denied: Mutex<Vec<Range<u64>>>,
    maximum: usize,
}
impl Memory {
    fn new() -> Self {
        Self {
            bytes: Mutex::new((0..65536).map(|i| (i * 31) as u8).collect()),
            reads: Mutex::default(),
            denied: Mutex::default(),
            maximum: usize::MAX,
        }
    }
    fn put(&self, at: usize, bytes: &[u8]) {
        self.bytes.lock().expect("bytes")[at..at + bytes.len()].copy_from_slice(bytes);
    }
}
impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads
            .lock()
            .expect("reads")
            .push((address, bytes.len()));
        let error =
            || RegistryError::new("test", "memory", format!("{address:#x}/{}", bytes.len()));
        let end = address.checked_add(bytes.len() as u64).ok_or_else(error)?;
        if bytes.len() > self.maximum
            || self
                .denied
                .lock()
                .expect("denied")
                .iter()
                .any(|r| address < r.end && end > r.start)
        {
            return Err(error());
        }
        let held = self.bytes.lock().expect("bytes");
        let source = held.get(address as usize..end as usize).ok_or_else(error)?;
        bytes.copy_from_slice(source);
        Ok(())
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.put(address as usize, bytes);
        Ok(())
    }
}
fn fields(count: usize) -> Vec<(WordPath, usize)> {
    (0..count)
        .map(|i| (WordPath::user_data(0).behind(i as u32 * 4), 4))
        .collect()
}
fn values(
    plan: &Plan,
    scratch: &mut Scratch,
    user: &[u32],
    memory: &Memory,
) -> Result<Vec<Vec<u32>>, crate::model::Error> {
    plan.with(scratch, user, memory, |words| {
        (0..plan.fields.len())
            .map(|_| words.next().map(<[u32]>::to_vec))
            .collect()
    })
}

#[test]
fn prepare_64_adjacent_terminals_read_once_and_refresh_first_last_bytes() {
    let memory = Memory::new();
    let plan = Plan::new(fields(64));
    let mut scratch = Scratch::default();
    let first = values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("first");
    assert_eq!(*memory.reads.lock().expect("reads"), [(0x1000, 1024)]);
    let storage = (
        scratch.words.as_ptr(),
        scratch.locations.as_ptr(),
        scratch.bytes.as_ptr(),
    );
    memory.put(0x1000, &[77]);
    memory.put(0x13ff, &[99]);
    let changed = values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("changed");
    assert_ne!(first[0], changed[0]);
    assert_ne!(first[63], changed[63]);
    for _ in 0..1000 {
        values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("warm");
    }
    assert_eq!(
        storage,
        (
            scratch.words.as_ptr(),
            scratch.locations.as_ptr(),
            scratch.bytes.as_ptr()
        )
    );
    assert!(scratch.words.is_empty() && scratch.locations.is_empty() && scratch.bytes.is_empty());
}

#[test]
fn prepare_holes_protection_and_combined_failure_use_original_exact_errors() {
    let memory = Memory::new();
    let mut scratch = Scratch::default();
    memory.denied.lock().expect("denied").push(0x1010..0x1020);
    let plan = Plan::new([
        (WordPath::user_data(0).behind(0), 4),
        (WordPath::user_data(0).behind(8), 4),
    ]);
    values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("never reads hole");
    assert_eq!(
        *memory.reads.lock().expect("reads"),
        [(0x1000, 16), (0x1020, 16)]
    );
    let adjacent = Plan::new(fields(2));
    let expected =
        crate::services::renderer::stages::words_at(&fields(2)[1].0, &[0x1000, 0], &memory, 4)
            .expect_err("protected")
            .to_string();
    assert_eq!(
        values(&adjacent, &mut scratch, &[0x1000, 0], &memory)
            .expect_err("exact error")
            .to_string(),
        expected
    );
    memory.denied.lock().expect("denied").clear();
    memory.put(0x1010, &[123]);
    assert_eq!(
        values(&adjacent, &mut scratch, &[0x1000, 0], &memory).expect("remapped")[1][0] & 255,
        123
    );
    let mut limited = Memory::new();
    limited.maximum = 16;
    let all = Plan::new(fields(64));
    values(&all, &mut scratch, &[0x1000, 0], &limited).expect("union failure falls back");
    assert_eq!(limited.reads.lock().expect("reads").len(), 65);
}

#[test]
fn prepare_nested_parents_are_fresh_and_errors_keep_consumption_order() {
    let memory = Memory::new();
    let mut scratch = Scratch::default();
    memory.put(0x1000, &0x2000u64.to_le_bytes());
    memory.put(0x2000, &0x3000u64.to_le_bytes());
    let path = WordPath::user_data(0).behind(0).behind(0).behind(0);
    let plan = Plan::new([(path, 4)]);
    let a = values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("nested");
    assert_eq!(
        *memory.reads.lock().expect("reads"),
        [(0x1000, 8), (0x2000, 8), (0x3000, 16)]
    );
    memory.put(0x1000, &0x2100u64.to_le_bytes());
    memory.put(0x2100, &0x3100u64.to_le_bytes());
    memory.put(0x3100, &[1; 16]);
    assert_ne!(
        a,
        values(&plan, &mut scratch, &[0x1000, 0], &memory).expect("new parents")
    );
    let plan = Plan::new([(WordPath::user_data(0), 1), (WordPath::user_data(255), 4)]);
    plan.with(&mut scratch, &[7], &memory, |cursor| {
        assert_eq!(cursor.next()?, &[7]);
        assert!(cursor.next().is_err());
        Ok(())
    })
    .expect("later error not returned before first field");
    assert!(
        crate::services::renderer::stages::words_at(
            &WordPath::user_data(0),
            &[0],
            &memory,
            usize::MAX
        )
        .is_err()
    );
    assert!(
        crate::services::renderer::stages::words_at(
            &WordPath::user_data(0).behind(u32::MAX),
            &[u32::MAX; 2],
            &memory,
            usize::MAX
        )
        .is_err()
    );
    assert!(crate::services::renderer::stages::within_limit(u64::MAX, 4).is_err());
}

// Independent pre-plan traversal oracle, including its 48-bit pointer mask.
fn original(path: &WordPath, user: &[u32], memory: &Memory, count: usize) -> Vec<u32> {
    let read = |address, count| {
        let mut bytes = vec![0; count * 4];
        memory.read(address, &mut bytes).expect("oracle read");
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect::<Vec<_>>()
    };
    let pointer = |words: &[u32]| (words[0] as u64 | (words[1] as u64) << 32) & 0xffff_ffff_ffff;
    if path.hops.is_empty() {
        return user[path.register as usize..path.register as usize + count].to_vec();
    }
    let mut at = pointer(&user[path.register as usize..]);
    for hop in &path.hops[..path.hops.len() - 1] {
        at = pointer(&read(at + *hop as u64 * 4, 2));
    }
    read(at + *path.hops.last().expect("last") as u64 * 4, count)
}

#[test]
fn prepare_generated_shapes_equal_independent_original_traversal() {
    let memory = Memory::new();
    let mut scratch = Scratch::default();
    for seed in 0..50u32 {
        memory.put(0x1000, &0x2000u64.to_le_bytes());
        let mut user = vec![seed; 32];
        user[..4].copy_from_slice(&[0x3000, 0, 0x1000, 0]);
        let fields: Vec<_> = (0..32)
            .map(|i| {
                let count = [1, 4, 8][(i % 3) as usize];
                let path = match i % 3 {
                    0 => WordPath::user_data(0).behind(i * 8),
                    1 => WordPath::user_data(2).behind(0).behind(i * 8),
                    _ => WordPath::user_data(8),
                };
                (path, count)
            })
            .collect();
        memory.put(0x3000 + seed as usize * 4, &seed.to_le_bytes());
        let expected: Vec<_> = fields
            .iter()
            .map(|(p, n)| original(p, &user, &memory, *n))
            .collect();
        assert_eq!(
            values(&Plan::new(fields), &mut scratch, &user, &memory).expect("planned"),
            expected
        );
    }
}
