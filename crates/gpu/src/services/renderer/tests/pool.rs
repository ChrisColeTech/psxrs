use std::sync::atomic::{AtomicU64, Ordering};

use os::{GuestAccess, RegistryError};

use super::Pool;
use crate::constants::{READ_POOL_BUFFERS, READ_POOL_BYTES};
use crate::services::measured::Kind;
use crate::services::renderer::bindings::read;

/// Guest memory from address 0 that counts the bytes read from it.
struct Counting(Vec<u8>, AtomicU64);

impl GuestAccess for Counting {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        let held = self.0.get(start..start + bytes.len());
        let held = held.ok_or_else(|| RegistryError::new("test", "read", "outside"))?;
        bytes.copy_from_slice(held);
        self.1.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test", "write", "not written"))
    }
}

/// A read into a buffer that held other bytes gives exactly the new range, longer or shorter,
/// and reads every byte of it each time; a read that fails gives no bytes.
#[test]
fn a_read_into_a_kept_buffer_has_only_what_it_read() {
    let bytes: Vec<u8> = (0..4096u32).map(|it| (it * 7 + 3) as u8).collect();
    let memory = Counting(bytes.clone(), AtomicU64::new(0));
    let mut pool = Pool::default();
    let read_at = |pool: &mut Pool, at: usize, length: usize| {
        read(Kind::Streams, (&memory, pool), at as u64, length as u64)
    };
    for (at, length) in [(100, 1000), (7, 3000), (2000, 10), (0, 4096), (5, 1)] {
        let found = read_at(&mut pool, at, length).expect("read");
        assert_eq!(found, bytes[at..at + length], "{at:#x}+{length:#x}");
        pool.keep(found);
    }
    let all = 1000 + 3000 + 10 + 4096 + 1;
    assert_eq!(
        memory.1.load(Ordering::Relaxed),
        all,
        "every byte, every time"
    );
    assert!(
        read_at(&mut pool, 4000, 200).is_err(),
        "past the memory's end"
    );
    let after = read_at(&mut pool, 10, 20).expect("read");
    assert_eq!(after, bytes[10..30]);
}

/// Opt-in (`PSXRS_POOL_COST=1`, in release): a draw-sized read into a new buffer and then
/// freed, against one into a kept buffer. Memory is this process's own, not a guest's.
#[test]
fn what_a_kept_buffer_saves() {
    if std::env::var_os("PSXRS_POOL_COST").is_none() {
        return;
    }
    const LENGTH: usize = 600 << 10;
    const READS: u32 = 2000;
    let memory = Counting(vec![5; 64 << 20], AtomicU64::new(0));
    let mut pool = Pool::default();
    for round in 0..5 {
        let mut each = [0.0; 2];
        for (way, time) in each.iter_mut().enumerate() {
            let start = std::time::Instant::now();
            for index in 0..READS {
                let at = (index as usize * LENGTH) % (60 << 20);
                let found = match way {
                    0 => crate::services::renderer::stages::read(&memory, at as u64, LENGTH as u64),
                    _ => read(
                        Kind::Streams,
                        (&memory, &mut pool),
                        at as u64,
                        LENGTH as u64,
                    ),
                };
                let found = std::hint::black_box(found.expect("read"));
                if way == 1 {
                    pool.keep(found);
                }
            }
            *time = start.elapsed().as_secs_f64() * 1e6 / f64::from(READS);
        }
        println!(
            "round {round}: a new buffer {:.1} us, a kept one {:.1} us",
            each[0], each[1]
        );
    }
}

/// A buffer comes back with exactly the length asked for, whatever it held before, and a kept
/// one is used again for any length its size class holds (a power of two, at least 64).
#[test]
fn a_kept_buffer_has_the_new_length_and_its_class_holds_it() {
    let mut pool = Pool::default();
    let (small, large) = (vec![7; 100], vec![9; 1024]);
    let (small_at, large_at) = (small.as_ptr(), large.as_ptr());
    pool.keep(large);
    pool.keep(small);
    // 100 bytes hold every length of class 64.
    let taken = pool.take(60);
    assert_eq!((taken.len(), taken.as_ptr()), (60, small_at));
    let longer = pool.take(900);
    assert_eq!((longer.len(), longer.as_ptr()), (900, large_at));
    assert!(
        longer.iter().all(|byte| *byte == 9),
        "nothing was zeroed that needn't be"
    );
    // Nothing of its class is kept now: a new one, with the class's whole room; a kept
    // buffer too small for its class isn't used.
    pool.keep(taken);
    let new = pool.take(100);
    assert_eq!((new.len(), new.capacity()), (100, 128));
    assert_ne!(new.as_ptr(), small_at);
}

/// What the pool keeps stays within its bytes, counted by capacity, and buffers given back
/// past that are freed. As in the count's test, the 7s show which buffers were kept: a kept
/// one of the same length still holds them, and a new one starts as zeros.
#[test]
fn the_pool_keeps_no_more_than_its_bytes() {
    let mut pool = Pool::default();
    let half = READ_POOL_BYTES / 2;
    pool.keep(vec![7; half]);
    pool.keep(vec![7; half]);
    pool.keep(vec![7; 1]);
    // The halves first: the smallest kept buffer that fits one byte would be a half.
    let halves = [pool.take(half), pool.take(half)];
    assert!(
        halves
            .iter()
            .all(|kept| kept[0] == 7 && kept[half - 1] == 7)
    );
    let third = pool.take(1);
    assert_eq!(
        third,
        [0],
        "the third wasn't kept: the first two filled the bytes"
    );
    // Too large alone, with nothing else kept.
    pool.keep(vec![7; READ_POOL_BYTES + 1]);
    assert_eq!(pool.take(READ_POOL_BYTES + 1)[0], 0, "it wasn't kept");
    pool.keep(Vec::new());
    assert!(pool.take(0).is_empty());
}

/// No more buffers than its count are kept, however small they are. A kept buffer of the same
/// length still holds its old bytes (the read overwrites them), and a new one starts as zeros,
/// so the 9s show which ones were kept. (Addresses wouldn't: freed memory is used again.)
#[test]
fn the_pool_keeps_no_more_than_its_count() {
    let mut pool = Pool::default();
    for _ in 0..READ_POOL_BUFFERS + 10 {
        pool.keep(vec![9; 64]);
    }
    let taken: Vec<Vec<u8>> = (0..READ_POOL_BUFFERS + 10).map(|_| pool.take(64)).collect();
    let kept = taken
        .iter()
        .filter(|buffer| buffer.as_slice() == [9; 64])
        .count();
    let new = taken
        .iter()
        .filter(|buffer| buffer.as_slice() == [0; 64])
        .count();
    assert_eq!((kept, new), (READ_POOL_BUFFERS, 10));
}

/// The reads phase's new timers count their work: a take from the pool and an indexed draw's
/// index range, each once.
#[test]
fn takes_and_index_ranges_are_timed() {
    use crate::services::measured::{self, Span};
    use crate::services::renderer::vertex_range::Reach;
    let _alone = measured::measuring_alone();
    let submit = measured::submit();
    let mut pool = Pool::default();
    let indices = (vec![3, 0, 1, 0, 2, 0], ash::vk::IndexType::UINT16);
    let reach = Reach::new(Some(&indices), 3, 0, 1);
    let taken = pool.take(16);
    pool.keep(taken);
    drop(submit);
    let spans = measured::taken_spans();
    assert_eq!(spans[Span::IndexRange as usize].0, 1);
    assert_eq!(spans[Span::PoolTakes as usize].0, 1);
    assert_eq!(reach.first_vertex(), 1, "the least index");
}

/// S7c-2: within one draw, the same range is read once; another range, or the next draw,
/// reads memory again and sees what it holds then.
#[test]
fn a_buffer_is_read_once_in_a_draw_and_again_in_the_next() {
    let mut bytes: Vec<u8> = (0..4096u32).map(|it| (it * 5 + 1) as u8).collect();
    let memory = Counting(bytes.clone(), AtomicU64::new(0));
    let mut pool = Pool::default();
    pool.draw_begins();
    let first = read(Kind::Buffers, (&memory, &mut pool), 64, 256).expect("read");
    pool.read_in_this_draw(64, &first);
    let again = pool.read_this_draw(64, 256).expect("same range, same draw");
    assert_eq!(again, first);
    assert_eq!(memory.1.load(Ordering::Relaxed), 256, "read once");
    assert!(pool.read_this_draw(64, 255).is_none(), "another length");
    assert!(pool.read_this_draw(65, 256).is_none(), "another place");
    pool.draw_begins();
    assert!(
        pool.read_this_draw(64, 256).is_none(),
        "the next draw reads again"
    );
    bytes[100] ^= 0xff;
    let memory = Counting(bytes.clone(), AtomicU64::new(0));
    let next = read(Kind::Buffers, (&memory, &mut pool), 64, 256).expect("read");
    assert_eq!(next[36], bytes[100], "what memory holds now");
}

#[test]
fn a_write_lets_go_of_only_the_texture_reads_it_overlaps() {
    use crate::services::renderer::request::TextureBytes;
    let mut pool = Pool::default();
    for address in [0x1000, 0x2000, 0x3000] {
        pool.cache_texture(address, 0x1000, TextureBytes::New(vec![1; 0x1000]), None);
    }
    pool.forget_textures_in((0x2ffc, 8));
    assert!(
        pool.cached_texture(0x1000, 0x1000).is_some(),
        "before the write"
    );
    assert!(
        pool.cached_texture(0x2000, 0x1000).is_none(),
        "its last word"
    );
    assert!(
        pool.cached_texture(0x3000, 0x1000).is_none(),
        "its first word"
    );
    pool.forget_textures_in((0x2000, 0x1000));
    assert!(
        pool.cached_texture(0x1000, 0x1000).is_some(),
        "ends where the write starts"
    );
    pool.forget_textures_in((0x1800, 0));
    assert!(
        pool.cached_texture(0x1000, 0x1000).is_some(),
        "an empty write"
    );
}
