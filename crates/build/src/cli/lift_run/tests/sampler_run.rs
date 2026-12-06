use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::*;
use crate::services::platform::current_thread_id;

/// Spins in arithmetic only (no call, even unoptimized), looking at `stop` now and then.
#[inline(never)]
fn spin(stop: &AtomicBool) -> u64 {
    let mut x = 1u64;
    loop {
        let mut count = 0u32;
        while count < 1_000_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            count += 1;
        }
        if stop.load(Ordering::Relaxed) {
            return x;
        }
    }
}

/// Where `spin`'s code is: through the jump of an incremental link's thunk, if it has one.
fn spin_address() -> u64 {
    let memory = ProcessMemory::this_process().expect("own process");
    let mut address = spin as fn(&AtomicBool) -> u64 as usize as u64;
    let mut jump = [0u8; 5];
    memory.read(address, &mut jump).expect("code");
    if jump[0] == 0xe9 {
        let offset = i32::from_le_bytes(jump[1..5].try_into().expect("rel32"));
        address = address.wrapping_add(5).wrapping_add(offset as i64 as u64);
    }
    address
}

/// A host test thread spinning in a known function: nearly every sample lands in it, and the
/// sampler keeps about its rate. While the thread is marked as in an import, its samples are HLE.
#[test]
fn a_thread_spinning_in_a_known_function_is_sampled_there() {
    let start = spin_address();
    let symbols = Symbols::new(
        vec![(start, "f_140000abc".to_owned())],
        vec![(start, start + 0x400)],
    );
    let stop = AtomicBool::new(false);
    let os_id = AtomicU32::new(0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            os_id.store(current_thread_id(), Ordering::Release);
            std::hint::black_box(spin(&stop));
        });
        while os_id.load(Ordering::Acquire) == 0 {
            std::thread::yield_now();
        }
        let mut sampling = Sampling::default();
        let thread = SampledThread::open(os_id.load(Ordering::Acquire)).expect("open");
        sampling.watch(7, thread);
        let ticker = Ticker::every(words::TICK_MICROS).expect("timer");
        let begin = Instant::now();
        let modules = Modules::default();
        for _ in 0..300 {
            ticker.wait();
            sampling.take(&symbols, &modules);
        }
        let took = begin.elapsed();
        marks::enable();
        marks::enter(7, 1, 0x1_4000_0def);
        for _ in 0..50 {
            sampling.take(&symbols, &modules);
        }
        marks::leave(7);
        stop.store(true, Ordering::Relaxed);
        let tally = &sampling.totals()[&7];
        let inside = tally.count(Key::Lifted(0x1_4000_0abc));
        assert!(
            inside >= 285,
            "{inside} of 300 samples in the spinning function"
        );
        let mark = marks::Mark {
            index: 1,
            caller: 0x1_4000_0def,
        };
        assert_eq!(tally.count(Key::Import(mark)), 50);
        assert_eq!(tally.samples(), 350);
        // 300 ticks of 1 ms: well under a second even on a busy machine
        assert!(took.as_millis() < 1000, "300 ticks took {took:?}");
    });
}
