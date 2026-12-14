use std::thread::sleep;

use super::*;
use crate::constants::opcodes::DMA_DATA;
use crate::services::phases::{Phase, timed};

const PAUSE: Duration = Duration::from_millis(20);

fn alone() -> MutexGuard<'static, ()> {
    measuring_alone()
}

/// What the submits that ended did, and that their parts are exactly their whole time.
fn taken() -> Totals {
    let totals = std::mem::take(&mut done().0);
    let own: Duration = totals.spans.iter().map(|(_, own)| *own).sum();
    let parts = own + totals.phases + totals.cost + totals.rest;
    assert_eq!(parts, totals.submitting, "{totals:?}");
    totals
}

fn own(totals: &Totals, span: Span) -> (u64, Duration) {
    totals.spans[span as usize]
}

/// A timer leaves out the timers, phases and tracking inside it, also one of its own kind.
/// What no timer has is the rest. A phase's line leaves the tracking out.
#[test]
fn nested_times_add_up_to_the_submit() {
    let _alone = alone();
    let submit = submit();
    sleep(PAUSE);
    spent(Span::Packets, || {
        sleep(PAUSE);
        spent(Span::Draws, || {
            timed(Phase::Reads, || {
                sleep(PAUSE);
                read(Kind::Textures, 0x1000, 16, || sleep(PAUSE));
            });
            spent(Span::Draws, || sleep(PAUSE * 3));
        });
    });
    drop(submit);
    let totals = taken();
    assert!(totals.phases >= PAUSE * 2);
    assert!(totals.rest >= PAUSE && totals.rest < totals.submitting - PAUSE * 6);
    let (packets, draws) = (own(&totals, Span::Packets), own(&totals, Span::Draws));
    assert_eq!((packets.0, draws.0), (1, 2));
    assert!(packets.1 >= PAUSE && draws.1 >= PAUSE * 3, "{totals:?}");
    // With all the sleep inside it counted again, each would be longer than this.
    assert!(packets.1 < totals.submitting - PAUSE * 6, "{totals:?}");
    assert!(draws.1 < totals.submitting - PAUSE * 4, "{totals:?}");
    assert!(totals.reads[Kind::Textures as usize].time >= PAUSE);
}

/// A phase is told exactly what tracking cost inside it, also in a timer that has ended.
#[test]
fn a_phase_is_told_what_tracking_cost() {
    let _alone = alone();
    let submit = submit();
    tracked(|_| sleep(PAUSE));
    let phase = enter_phase();
    tracked(|_| sleep(PAUSE));
    spent(Span::Dma, || tracked(|_| sleep(PAUSE)));
    let cost = leave_phase(phase, PAUSE * 10);
    assert!(cost >= PAUSE * 2);
    let all = with(|open| open.enter(None)).and_then(|it| with(|open| open.leave(it, PAUSE)));
    assert_eq!(all, Some(Duration::ZERO), "nothing was tracked in this one");
    drop(submit);
    let totals = std::mem::take(&mut done().0);
    assert!(
        totals.cost >= cost + PAUSE,
        "the first was outside the phase"
    );
}

/// An error leaves through every timer, and the submit, with the times up to it.
#[test]
fn an_error_ends_its_timers() {
    let _alone = alone();
    let failing = || -> Result<(), String> {
        let _submit = submit();
        spent(Span::Packets, || {
            packet(DMA_DATA, &[], || {
                sleep(PAUSE);
                Err("stopped".to_owned())
            })?;
            spent(Span::Frees, || Ok(()))
        })
    };
    assert_eq!(failing(), Err("stopped".to_owned()));
    let totals = taken();
    assert_eq!(totals.submits, 1);
    assert!(own(&totals, Span::Dma).1 >= PAUSE);
    assert_eq!(own(&totals, Span::Packets).0, 1);
    assert_eq!(own(&totals, Span::Frees).0, 0, "the stop was before it");
    assert!(with(|_| ()).is_none(), "the submit is closed");
    // The next one starts from nothing.
    drop(submit());
    let next = taken();
    assert_eq!((next.submits, own(&next, Span::Dma).0), (1, 0));
}

/// Two threads' submits at once keep their own timers, and a thread without a submit adds
/// nothing.
#[test]
fn threads_do_not_share_timers() {
    let _alone = alone();
    std::thread::scope(|scope| {
        for span in [Span::Dma, Span::Fences] {
            scope.spawn(move || {
                let _submit = submit();
                spent(Span::Packets, || spent(span, || sleep(PAUSE)));
            });
        }
        scope.spawn(|| {
            spent(Span::Frees, || sleep(PAUSE));
            read(Kind::Indices, 1, 1, || ());
            write(1, 1);
        });
    });
    let totals = taken();
    assert_eq!((totals.submits, own(&totals, Span::Packets).0), (2, 2));
    for span in [Span::Dma, Span::Fences] {
        assert!(own(&totals, span).0 == 1 && own(&totals, span).1 >= PAUSE);
    }
    assert_eq!(own(&totals, Span::Frees).0, 0);
    assert_eq!(totals.reads, <[_; 5]>::default());
    assert_eq!(totals.points.iter().sum::<u64>(), 2, "two buffer starts");
}

/// With the coarse timers only (`PSXRS_LIFT_PROGRESS=1`), a fine timer is not taken: its time
/// is its coarse timer's own, and a read's place is not tracked. Fine again, both are.
#[test]
fn coarse_measuring_leaves_the_fine_timers_out() {
    let _alone = alone();
    let frame = || {
        let submit = submit();
        spent(Span::Draws, || {
            spent(Span::PoolTakes, || sleep(PAUSE));
            read(Kind::Buffers, 0x1000, 16, || ());
        });
        drop(submit);
        taken()
    };
    start_measuring(false);
    let coarse = frame();
    start_measuring(true);
    let fine = frame();
    assert_eq!(own(&coarse, Span::PoolTakes).0, 0);
    let draws = own(&coarse, Span::Draws);
    assert!(draws.0 == 1 && draws.1 >= PAUSE, "{coarse:?}");
    assert_eq!(coarse.reads, <[_; 5]>::default());
    assert_eq!(own(&fine, Span::PoolTakes).0, 1);
    assert!(own(&fine, Span::Draws).1 < PAUSE, "{fine:?}");
    assert_eq!(fine.reads[Kind::Buffers as usize].places, 1);
}

/// Packet runs are split by kind (FLWIN-SPEED C5): a dispatch has its own coarse timer and a
/// register write a fine one (there are many a draw), which the packet run's time leaves out.
#[test]
fn dispatches_and_register_writes_have_their_own_timers() {
    use crate::constants::opcodes::{DISPATCH_DIRECT, SET_CONTEXT_REGISTER};
    let _alone = alone();
    let frame = || {
        let submit = submit();
        spent(Span::Packets, || {
            packets::timed(DISPATCH_DIRECT, &[], || sleep(PAUSE));
            packets::timed(SET_CONTEXT_REGISTER, &[], || sleep(PAUSE));
        });
        drop(submit);
        taken()
    };
    start_measuring(false);
    let coarse = frame();
    start_measuring(true);
    let fine = frame();
    let counted = |totals: &Totals, span| own(totals, span).0;
    assert_eq!(counted(&coarse, Span::Dispatches), 1);
    assert_eq!(counted(&coarse, Span::RegisterWrites), 0);
    assert!(
        own(&coarse, Span::Packets).1 >= PAUSE,
        "the register write's: {coarse:?}"
    );
    for span in [Span::Dispatches, Span::RegisterWrites] {
        let (count, time) = own(&fine, span);
        assert!(count == 1 && time >= PAUSE, "{span:?}: {fine:?}");
    }
    assert!(own(&fine, Span::Packets).1 < PAUSE, "{fine:?}");
}

#[path = "cost.rs"]
mod cost;
#[path = "known.rs"]
mod known;
#[path = "repeats.rs"]
mod repeats;
