use std::hint::black_box;

use super::*;
use crate::constants::opcodes::INCREMENT_DRAW_COUNTER;

const CALLS: u32 = 2_000_000;
/// A frame like the battle's: its draws, the reads and executor writes of each, and how many
/// different places the reads go to.
const DRAWS: u64 = 262;
const READS: u64 = 25;
const WRITES: u64 = 3;
const PLACES: u64 = 1500;

fn each(mut call: impl FnMut()) -> f64 {
    let start = Instant::now();
    (0..CALLS).for_each(|_| call());
    start.elapsed().as_nanos() as f64 / f64::from(CALLS)
}

/// Opt-in (`PSXRS_MEASURED_COST=1`, in release, with only this test): what a hook costs when
/// nothing is measured, and what tracking a synthetic frame costs when it is. It asserts
/// nothing about time.
#[test]
fn what_measuring_costs() {
    if std::env::var_os("PSXRS_MEASURED_COST").is_none() {
        return;
    }
    assert!(!on(), "run this test alone");
    let empty = each(|| _ = black_box(1));
    let span = each(|| _ = black_box(spent(Span::Dma, || black_box(1))));
    let hook = each(|| _ = black_box(read(Kind::Textures, black_box(1), 1, || 1)));
    println!("off: nothing {empty:.2} ns, a timer {span:.2} ns, a read {hook:.2} ns");
    let _alone = alone();
    for _ in 0..5 {
        let open = submit();
        for draw in 0..DRAWS {
            for index in 0..READS {
                let place = (draw * READS + index) % PLACES;
                read(Kind::Buffers, place << 12, 256, || ());
            }
            packets::timed(INCREMENT_DRAW_COUNTER, &[], || {
                (0..WRITES).for_each(|index| write(1 << 40 | (draw * 64 + index * 16), 16));
            });
        }
        drop(open);
        let totals = taken();
        let reads = totals.reads[Kind::Buffers as usize].all.0;
        println!(
            "on: {reads} reads and {} writes: tracking {:?}, the submit {:?}",
            DRAWS * WRITES,
            totals.cost,
            totals.submitting
        );
    }
}
