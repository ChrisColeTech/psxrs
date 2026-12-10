use super::{Flush, NAMES, Totals};

/// Every reason has its own name and counts, in order, and they are taken once.
#[test]
fn reasons_are_counted_apart_and_taken_once() {
    let reasons = [
        (Flush::EndOfPipe, "end of pipe"),
        (Flush::EndOfShader, "end of shader"),
        (Flush::Wait, "wait"),
        (Flush::BufferEnd, "buffer end"),
        (Flush::Full, "full"),
        (Flush::TargetReplaced, "target replaced"),
        (Flush::TargetShown, "target shown"),
        (Flush::Alone, "alone"),
        (Flush::TargetCleared, "target cleared"),
        (Flush::TableChanged, "table changed"),
        (Flush::LiveRead, "live read"),
        (Flush::WaveDispatches, "wave dispatches"),
    ];
    assert_eq!(reasons.len(), NAMES.len());
    let totals = Totals::new();
    for (index, (reason, _)) in reasons.iter().enumerate() {
        for _ in 0..=index {
            totals.add(*reason, 10);
        }
    }
    let wanted: Vec<_> = (1..)
        .zip(reasons)
        .map(|(count, (_, name))| (name, count, count * 10))
        .collect();
    assert_eq!(totals.take(), wanted);
    let again = totals.take();
    assert!(again.iter().all(|taken| (taken.1, taken.2) == (0, 0)));
}
