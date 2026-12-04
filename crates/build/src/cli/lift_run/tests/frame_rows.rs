use std::time::{Duration, Instant};

use super::super::graphics_rate::Kind;
use super::Rows;

const HEADER: &str = "#end_ms,interval_ms,flip_ms,submits,submit_ms,reads_ms,programs_ms,\
                      pipelines_ms,batches_ms,batch_waits_ms,waits_ms,modules,pipelines\n";

fn text(rows: Rows<Vec<u8>>) -> String {
    String::from_utf8(rows.into_inner()).expect("utf-8 rows")
}

/// The renderer's totals with `ms` in every phase and `made` modules and pipelines.
fn totals(ms: u64, made: u64) -> gpu::FrameParts {
    let time = Duration::from_millis(ms);
    gpu::FrameParts {
        reads: time,
        programs: time * 2,
        pipelines: time * 3,
        batches: time,
        batch_waits: time,
        waits: time,
        modules: made,
        pipelines_made: made * 2,
    }
}

/// The start's wall-clock time and the header, then one row per flip: the first has no
/// interval; submits between flips are counted into the next flip's row and start from nothing
/// after it. Each row has what the renderer spent since the last one.
#[test]
fn a_row_per_flip_with_its_submits() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let none = gpu::FrameParts::default();
    let mut rows = Rows::new(Vec::new(), start, 1_700_000_000_123).expect("header");
    rows.add(Kind::Submit, Duration::from_micros(1_500), at(5), none)
        .expect("submit");
    rows.add(
        Kind::Flip,
        Duration::from_micros(2_250),
        at(10),
        totals(1, 1),
    )
    .expect("first flip");
    rows.add(Kind::Submit, Duration::from_millis(3), at(12), none)
        .expect("submit");
    rows.add(Kind::Submit, Duration::from_millis(4), at(20), none)
        .expect("submit");
    rows.add(Kind::Flip, Duration::from_millis(1), at(27), totals(3, 4))
        .expect("second flip");
    rows.add(Kind::Flip, Duration::from_millis(1), at(44), totals(3, 4))
        .expect("third flip");
    assert_eq!(
        text(rows),
        format!(
            "#start_unix_ms=1700000000123\n{HEADER}\
             10.000,,2.250,1,1.500,1.000,2.000,3.000,1.000,1.000,1.000,1,2\n\
             27.000,17.000,1.000,2,7.000,2.000,4.000,6.000,2.000,2.000,2.000,3,6\n\
             44.000,17.000,1.000,0,0.000,0.000,0.000,0.000,0.000,0.000,0.000,0,0\n"
        )
    );
}

/// Submits with no flip after them write nothing.
#[test]
fn submits_alone_write_no_row() {
    let start = Instant::now();
    let mut rows = Rows::new(Vec::new(), start, 5).expect("header");
    rows.add(
        Kind::Submit,
        Duration::from_millis(2),
        start,
        gpu::FrameParts::default(),
    )
    .expect("submit");
    assert_eq!(text(rows), format!("#start_unix_ms=5\n{HEADER}"));
}
