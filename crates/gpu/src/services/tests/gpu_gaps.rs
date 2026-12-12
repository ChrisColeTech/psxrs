use super::gaps;
use crate::services::flushes::Flush;

/// Overlapping spans count once as busy; each gap is the idle time before the submission that
/// ended it, and a handover shorter than the least gap is not idle.
#[test]
fn the_device_is_idle_between_spans_and_each_gap_is_named_by_what_ended_it() {
    let ms = 1_000_000;
    let mut spans = vec![
        (Flush::WaveDispatches, [10 * ms, 14 * ms]),
        (Flush::Full, [0, 4 * ms]),
        (Flush::EndOfPipe, [3 * ms, 6 * ms]),
        (Flush::Full, [14 * ms + 50_000, 15 * ms]),
    ];
    let (busy, idle, before) = gaps(&mut spans);
    assert_eq!(busy, 6 * ms + 4 * ms + ms - 50_000);
    assert_eq!(idle, 4 * ms);
    assert_eq!(before[Flush::WaveDispatches as usize], (4 * ms, 1));
    assert_eq!(before[Flush::Full as usize], (0, 0));
}
