use super::super::kinds::SPANS;
use super::*;
use crate::constants::opcodes::DRAW_INDEX_AUTO;

fn rest(milliseconds: u64) {
    sleep(Duration::from_millis(milliseconds));
}

fn at_least(name: &str, found: Duration, milliseconds: u64, totals: &Totals) {
    let known = Duration::from_millis(milliseconds);
    assert!(
        found >= known,
        "{name}: {found:?}, below {known:?}: {totals:?}"
    );
}

/// A whole submit whose every step sleeps for a known time. A sleep can't be shorter than
/// asked, however busy the machine is, so each line must be at least its own sleeps, and the
/// lines must add up exactly to the submit's time (`taken`), which must be within a clock
/// read around the whole submit. A step's time that went to another line, or to none, leaves
/// its own line short. Time counted twice makes the lines add up to more than that clock. The
/// checks don't depend on how long the machine takes beyond the sleeps. Another thread's
/// timers and phases meanwhile add nothing.
#[test]
fn every_line_has_its_own_known_time() {
    let _alone = alone();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..10 {
                spent(Span::Frees, || rest(20));
                timed(Phase::Reads, || rest(20));
            }
        });
        let start = Instant::now();
        let submit = submit();
        rest(40);
        spent(Span::CommandReads, || rest(80));
        // A phase with no timer around it.
        timed(Phase::Textures, || rest(120));
        spent(Span::Packets, || {
            rest(160);
            packets::timed(DRAW_INDEX_AUTO, &[], || {
                rest(200);
                timed(Phase::Reads, || rest(60));
                timed(Phase::Programs, || {
                    rest(20);
                    tracked(|_| rest(240));
                });
                let record = |(): &()| {
                    rest(280);
                    timed(Phase::Draws, || rest(20));
                };
                draw((), record, drop);
            });
        });
        // After every timer, and still in the submit.
        rest(40);
        drop(submit);
        let whole = start.elapsed();
        let totals = taken();
        assert!(
            totals.submitting <= whole,
            "{whole:?} around it: {totals:?}"
        );
        at_least("the submit", totals.submitting, 1260, &totals);
        at_least("outside every timer", totals.rest, 80, &totals);
        at_least("phases", totals.phases, 220, &totals);
        at_least("tracking", totals.cost, 240, &totals);
        let spans = [
            (Span::CommandReads, 80),
            (Span::Packets, 160),
            (Span::Draws, 200),
            (Span::DeviceSetup, 280),
            (Span::Frees, 0),
        ];
        for (span, known) in spans {
            assert_eq!(own(&totals, span).0, 1, "{span:?}");
            at_least(&format!("{span:?}"), own(&totals, span).1, known, &totals);
        }
        let others = SPANS.len() - spans.len();
        let rest_of_them = totals.spans.iter().filter(|(count, _)| *count == 0).count();
        assert_eq!(rest_of_them, others, "no other timer ran: {totals:?}");
    });
}
