use super::*;

const INPUT: u64 = 0x8_691a_7b20;
const LENGTH: u64 = 151968;

fn fixture() -> Recorder {
    Recorder::new(Arc::new(History::new()))
}

fn lane(run: u64, ordinal: u64, program: u64) -> Lane {
    Lane {
        run,
        retired: 17,
        ordinal,
        command: 100 + run,
        scratch: 0x42281bc2950,
        program,
        key: program + 1,
        groups: [if program == PRODUCER { 198 } else { 2 }, 1, 1],
    }
}

fn record(trace: &mut Recorder, lane: Lane, writer: u64) {
    let producer = lane.program == PRODUCER;
    let count = if producer { 10 } else { 6 };
    let bindings = (0..count).map(|index| {
        let stored = if producer {
            (6..=8).contains(&index)
        } else {
            index == 5
        };
        let writes = producer && lane.ordinal == writer && index == 6;
        let reads = !producer && lane.ordinal == 1 && index == 1;
        let mut b = Binding {
            index,
            guest: (lane.run * 10000 + lane.ordinal * 10 + u64::from(index)) * 16,
            logical: 16,
            padded: None,
            stored,
            offset: lane.ordinal * 256 + u64::from(index) * 16,
            size: 16,
            place: Placement::Copy {
                spans: 1,
                filled: false,
            },
        };
        if writes || reads {
            b.guest = INPUT;
            b.size = LENGTH;
            b.logical = LENGTH;
            b.offset = if reads { 22437904 } else { 18561760 };
        }
        b
    });
    trace.record(lane, count as usize, bindings);
}

fn producers(trace: &mut Recorder, run: u64, writer: u64) {
    for ordinal in 1..=68 {
        record(trace, lane(run, ordinal, PRODUCER), writer);
    }
    trace.seal(run, 68);
}

fn pair(trace: &mut Recorder, run: u64, writer: u64) {
    producers(trace, run, writer);
    for ordinal in 1..=4 {
        record(trace, lane(run + 1, ordinal, CONSUMER), writer);
    }
    trace.seal(run + 1, 4);
}

fn text(trace: &Recorder, loss: bool) -> String {
    let mut out = Vec::new();
    trace.history.emit(loss, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

// Offline join from emitted metadata only. Do not bake the hypothesized writer into selection.
fn last_writer(text: &str) -> (u64, u32) {
    let mut ordinal = 0;
    let mut writer = None;
    for line in text.lines() {
        let field = |name: &str| line.split_whitespace().find_map(|v| v.strip_prefix(name));
        if let Some(number) = field("ordinal=") {
            ordinal = number.parse().unwrap();
        }
        if let Some(address) = field("guest=0x") {
            let guest = u64::from_str_radix(address, 16).unwrap();
            let store: u64 = field("store=").unwrap().parse().unwrap();
            let index = field("b").unwrap().parse().unwrap();
            if guest == INPUT && ordinal == 1 && index == 1 {
                assert_eq!(field("read="), Some("151968"));
                assert_eq!(field("offset="), Some("22437904"));
                return writer.unwrap();
            }
            if store > 0 && guest < INPUT + LENGTH && INPUT < guest + store {
                writer = Some((ordinal, index));
            }
        }
    }
    panic!("missing first consumer");
}

#[test]
fn close_keeps_first_and_loss_rotates_to_latest_including_a_different_writer() {
    let mut trace = fixture();
    pair(&mut trace, 1312, 24);
    let one = text(&trace, true);
    assert_eq!(last_writer(&one), (24, 6));
    assert_eq!(one.matches("producer lane ").count(), 72);
    assert_eq!(one.matches("producer b").count(), 704);
    assert!(one.contains("ordinal=24 cmd=0x584 program=929b8015"));
    assert!(one.contains("offset=18561760 size=151968 copy"));
    assert!(one.ends_with("producers end runs=1312:1313\n"));
    pair(&mut trace, 1314, 22);
    pair(&mut trace, 1316, 25);
    let first = text(&trace, false);
    assert!(first.contains("close first"));
    assert!(first.contains("runs=1312:1313 age=stale"));
    assert_eq!(last_writer(&first), (24, 6));
    let latest = text(&trace, true);
    assert!(latest.contains("loss latest"));
    assert!(latest.contains("runs=1316:1317 age=tail"));
    assert_eq!(last_writer(&latest), (25, 6));
    producers(&mut trace, 1318, 24);
    let stale = text(&trace, true);
    assert!(stale.contains("partial=68"));
    assert!(stale.contains("runs=1316:1317 age=stale uncertain=true"));
}

#[test]
fn a_fourth_consumer_is_not_a_sealed_window_and_a_fifth_disqualifies_it() {
    let mut trace = fixture();
    producers(&mut trace, 20, 24);
    for ordinal in 1..=4 {
        record(&mut trace, lane(21, ordinal, CONSUMER), 24);
    }
    assert!(text(&trace, true).contains("partial=72"));
    assert!(!text(&trace, false).contains("producers begin"));
    record(&mut trace, lane(21, 5, CONSUMER), 24);
    trace.seal(21, 5);
    assert!(text(&trace, true).contains("rejected-run=21"));
    assert!(!text(&trace, true).contains("producers begin"));
}

#[test]
fn missing_or_mixed_dispatches_do_not_form_a_pair() {
    let good = lane(41, 1, CONSUMER);
    for bad in [
        Lane { run: 42, ..good },
        Lane {
            retired: 18,
            ..good
        },
        Lane { scratch: 9, ..good },
    ] {
        let mut trace = fixture();
        producers(&mut trace, 40, 24);
        record(&mut trace, bad, 24);
        assert!(text(&trace, true).contains(&format!("mixed-run={}", bad.run)));
        assert!(trace.work.lanes.is_empty());
    }
    for ordinal in [2, 24, 68] {
        let mut trace = fixture();
        for i in 1..=68 {
            let program = if i == ordinal { 0 } else { PRODUCER };
            record(&mut trace, lane(40, i, program), 24);
        }
        trace.seal(40, 68);
        assert!(trace.work.lanes.is_empty());
    }
    let mut trace = fixture();
    producers(&mut trace, 40, 24);
    record(&mut trace, lane(41, 2, CONSUMER), 24);
    assert!(trace.work.lanes.is_empty());
    record(&mut trace, lane(42, 1, PRODUCER), 24);
    trace.seal(42, 2); // unobserved wave-model dispatch after the lane
    assert!(trace.work.lanes.is_empty());
}

#[test]
fn never_publish_a_truncated_binding_list() {
    let mut trace = fixture();
    for (run, n) in [(51, 13), (52, 11)] {
        let bindings = (0..n).map(|index| Binding {
            index,
            guest: INPUT,
            logical: 6,
            padded: Some(8),
            stored: false,
            offset: 0,
            size: 8,
            place: Placement::Kept { filled: true },
        });
        trace.record(lane(run, 1, PRODUCER), 13, bindings);
        assert!(text(&trace, true).contains(&format!("truncated-run={run}")));
        assert!(trace.work.bindings.is_empty());
    }
    pair(&mut trace, 53, 24);
    assert!(text(&trace, false).contains("runs=53:54"));
}

#[test]
fn exact_opt_in_and_unrelated_runs() {
    for value in [
        None,
        Some(""),
        Some("true"),
        Some("0"),
        Some("01"),
        Some("1 "),
    ] {
        assert!(report::attach(value).is_none());
    }
    assert!(report::wanted(Some("1")));
    let mut trace = fixture();
    for run in 1..=100 {
        record(&mut trace, lane(run, 1, CONSUMER), 24);
        trace.seal(run, 1);
    }
    assert!(text(&trace, false).ends_with("producers unmatched\n"));
    assert!(trace.work.bindings.is_empty());
}

#[test]
fn retirement_or_a_new_non_lane_run_makes_loss_evidence_stale() {
    let mut trace = fixture();
    pair(&mut trace, 1, 24);
    trace.retired(2);
    assert!(text(&trace, true).contains("runs=1:2 age=stale"));
    pair(&mut trace, 3, 24);
    trace.opened(5);
    assert!(text(&trace, true).contains("runs=3:4 age=stale"));
    producers(&mut trace, 5, 24);
    trace.retired(5);
    assert!(trace.work.lanes.is_empty());
    assert!(text(&trace, true).contains("mixed-run=5"));
}
