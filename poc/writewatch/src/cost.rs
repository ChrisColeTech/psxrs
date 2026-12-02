//! What the checks cost, against today's whole read: a report with and without reset, clean and
//! after every page was written, the guest's first store to a page after a reset, and the same
//! report while guest threads store into the area.

use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::host::{Guest, Settings};
use crate::probe::GUEST_WINDOW;
use crate::shared::{COMMAND_RESET, COMMAND_TOUCH};
use crate::sys::PAGE;

const SAMPLES: usize = 200;

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn micros<F: FnMut()>(mut work: F) -> f64 {
    let started = Instant::now();
    work();
    started.elapsed().as_secs_f64() * 1e6
}

pub fn run(writers: u32) -> Result<(), String> {
    println!(
        "{:>6} | {:>10} {:>10} {:>10} {:>10} | {:>12} {:>12} | {:>10}",
        "area", "reset", "no reset", "dirty", "guest", "touch reset", "touch again", "read"
    );
    for kb in [64u64, 1024, 4096, 16384] {
        let area = kb * 1024;
        let settings = Settings {
            reserve: GUEST_WINDOW,
            area,
            writers,
            kind: 0,
            jitter: 200,
        };
        let guest = Guest::start(&settings)?;
        let (process, base) = (guest.process, guest.base);
        let mut out = Vec::new();
        // The counter itself: the first touch of fresh pages makes them, one fault each.
        let fresh_ns = guest.control.run(COMMAND_TOUCH, 0);
        let fresh = guest.control.faults.load(Ordering::SeqCst);
        println!("       guest page faults making the area: {fresh} in {fresh_ns} ns");
        let mut sample = |reset: bool, dirty: bool| {
            median(
                (0..SAMPLES)
                    .map(|round| {
                        if dirty {
                            guest.control.run(COMMAND_TOUCH, round as u64);
                        }
                        micros(|| {
                            let _ = process.watch(base, area as usize, reset, &mut out);
                        })
                    })
                    .collect(),
            )
        };
        let reset = sample(true, false);
        let no_reset = sample(false, false);
        let dirty = sample(true, true);
        let own: Vec<f64> = (0..SAMPLES)
            .map(|_| guest.control.run(COMMAND_RESET, 0) as f64 / 1e3)
            .collect();
        let touch = |reset_first: bool| {
            median(
                (0..SAMPLES)
                    .map(|round| {
                        if reset_first {
                            let _ = process.watch(base, area as usize, true, &mut Vec::new());
                        }
                        guest.control.run(COMMAND_TOUCH, round as u64) as f64 / 1e3
                    })
                    .collect(),
            )
        };
        let (touch_reset, touch_again) = (touch(true), touch(false));
        let _ = process.watch(base, area as usize, true, &mut out);
        guest.control.run(COMMAND_TOUCH, 1);
        let after_reset = guest.control.faults.load(Ordering::SeqCst);
        guest.control.run(COMMAND_TOUCH, 2);
        let again = guest.control.faults.load(Ordering::SeqCst);
        println!(
            "       guest page faults touching {} pages: after a reset {after_reset}, again {again}",
            area / PAGE as u64
        );
        let mut bytes = vec![0u8; area as usize];
        let read = median(
            (0..SAMPLES)
                .map(|_| {
                    micros(|| {
                        let _ = process.read(base, &mut bytes);
                    })
                })
                .collect(),
        );
        println!(
            "{:>4}KB | {reset:>10.1} {no_reset:>10.1} {dirty:>10.1} {:>10.1} | {touch_reset:>12.1} {touch_again:>12.1} | {read:>10.1}",
            kb,
            median(own),
        );
        let pages = area / PAGE as u64;
        println!(
            "       per page: first store after a reset {:.0} ns, again {:.0} ns",
            touch_reset * 1e3 / pages as f64,
            touch_again * 1e3 / pages as f64
        );
    }
    println!("(microseconds, medians of {SAMPLES}; writers storing in the area: {writers})");
    Ok(())
}
