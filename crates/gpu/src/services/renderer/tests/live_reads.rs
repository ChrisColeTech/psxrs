use super::{LiveReads, MOST};

#[test]
fn a_write_waits_only_where_a_draw_reads_as_it_runs() {
    let mut live = LiveReads::default();
    assert!(!live.read_at(None) && !live.read_at(Some((0x1000, 4))));
    live.reads(0x1000, 0x100);
    live.reads(0x1040, 0x10);
    live.reads(0x8000, 0x10);
    live.reads(0x0f00, 0x400);
    let ranges: Vec<(u64, u64)> = (live.read.ranges.iter())
        .map(|(&at, &to)| (at, to))
        .collect();
    assert_eq!(
        ranges,
        [(0x0f00, 0x1300), (0x8000, 0x8010)],
        "overlapping ones are one"
    );
    assert!(live.read_at(None), "a write somewhere unknown waits");
    assert!(live.read_at(Some((0x12fc, 8))) && live.read_at(Some((0x0efc, 8))));
    assert!(!live.read_at(Some((0x1300, 4))) && !live.read_at(Some((0x0efc, 4))));
    live.clear();
    assert!(!live.read_at(None) && !live.read_at(Some((0x1000, 4))));
}

/// Before FPS-FL step 10 every dispatch after one such draw sent the draws and waited for the
/// recorder again (416 times a First Light frame).
#[test]
fn a_dispatch_sends_the_draws_once_until_another_reads_live() {
    let mut live = LiveReads::default();
    assert!(!live.unsent(None));
    live.reads(0x1000, 0x10);
    assert!(live.unsent(None), "the draw is not on the queue yet");
    assert!(
        !live.unsent(None),
        "it was sent: the next dispatch sends nothing"
    );
    assert!(
        live.read_at(Some((0x1008, 4))),
        "a host write still waits for it"
    );
    live.reads(0x1000, 0x10);
    assert!(
        live.unsent(None),
        "another draw reads the same bytes: it is sent too"
    );
    live.reads(0x2000, 0x10);
    live.clear();
    assert!(!live.unsent(None), "finished draws need no send");
}

/// Before FPS2-FL step 1 any dispatch sent the draws that read guest memory live and waited
/// for the recorder, wherever it stored (twice a First Light frame, 11 ms of it).
#[test]
fn a_dispatch_sends_the_draws_only_when_it_stores_where_one_reads() {
    let mut live = LiveReads::default();
    live.reads(0x1000, 0x100);
    live.reads(0x4000, 0x100);
    assert!(
        !live.unsent(Some(&[(0x2000, 0x100), (0x1100, 0x10)])),
        "it stores beside what they read: nothing is sent"
    );
    assert!(!live.unsent(Some(&[])), "it stores nothing");
    assert!(
        live.unsent(Some(&[(0x2000, 0x100), (0x10fc, 8)])),
        "the draws stayed unsent, and this one stores where one reads"
    );
    assert!(
        !live.unsent(Some(&[(0x1000, 0x100)])) && !live.unsent(None),
        "they are on the queue now, every one of them"
    );
    assert!(live.read_at(Some((0x4000, 4))), "a host write still waits");
    live.reads(0x8000, 0x10);
    assert!(
        !live.unsent(Some(&[(0x1000, 0x100)])),
        "only the draws since the last send count"
    );
    assert!(live.unsent(None), "a store somewhere unknown sends them");
}

#[test]
fn past_the_most_ranges_kept_every_write_waits() {
    let mut live = LiveReads::default();
    for index in 0..=MOST as u64 {
        assert!(!live.read_at(Some((0xffff_0000, 4))));
        live.reads(index * 0x1000, 0x10);
    }
    assert!(live.read.all && live.read_at(Some((0xffff_0000, 4))));
    assert!(
        live.unsent(Some(&[(0xffff_0000, 4)])),
        "and every store sends"
    );
    live.clear();
    assert!(!live.read_at(Some((0xffff_0000, 4))));
}
