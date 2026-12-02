use super::*;
use crate::constants::opcodes::DRAW_INDEX_AUTO;

/// How much longer than its sleeps a step may take.
const SLACK: Duration = Duration::from_millis(30);

fn rest(milliseconds: u64) {
    sleep(Duration::from_millis(milliseconds));
}

/// A whole submit whose every step is known from its sleeps, not from the totals. The sleeps
/// differ by more than the slack, so time on a wrong line, counted twice or lost shows, though
/// the parts would still add up. Another thread's timers and phases meanwhile add nothing.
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
            packet(DRAW_INDEX_AUTO, &[], || {
                rest(200);
                timed(Phase::Reads, || rest(60));
                timed(Phase::Programs, || {
                    rest(20);
                    tracked(|_| rest(240));
                });
                draw((), |()| {
                    rest(280);
                    timed(Phase::Draws, || rest(20));
                });
            });
        });
        // After every timer, and still in the submit.
        rest(40);
        drop(submit);
        let whole = start.elapsed();
        let totals = taken();
        let is = |name: &str, found: Duration, milliseconds: u64| {
            let known = Duration::from_millis(milliseconds);
            let right = found >= known && found <= known + SLACK;
            assert!(right, "{name}: {found:?}, not {known:?}: {totals:?}");
        };
        is("the submit", totals.submitting, 1260);
        assert!(whole >= totals.submitting && whole <= totals.submitting + SLACK);
        is("outside every timer", totals.rest, 80);
        is("phases", totals.phases, 220);
        is("tracking", totals.cost, 240);
        let spans = [
            (Span::CommandReads, 80),
            (Span::Packets, 160),
            (Span::Draws, 200),
            (Span::DeviceSetup, 280),
            (Span::Frees, 0),
        ];
        for (span, known) in spans {
            assert_eq!(own(&totals, span).0, 1, "{span:?}");
            is(&format!("{span:?}"), own(&totals, span).1, known);
        }
    });
}
