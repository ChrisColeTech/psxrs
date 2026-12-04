use std::time::{Duration, Instant};

use super::super::graphics_rate::Kind;
use super::Rows;
use crate::constants::frames::HEADER;

fn text(rows: Rows<Vec<u8>>) -> String {
    String::from_utf8(rows.into_inner()).expect("utf-8 rows")
}

/// The renderer's totals with `ms` in every phase and every read kind, `ms * 10` bytes in each
/// kind, and `made` modules and pipelines.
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
        read_kinds: [(time, ms * 10); gpu::READ_KINDS.len()],
    }
}

/// The read-kind columns of a row where each kind spent `ms` and read `ms * 10` bytes: the
/// looks, last, have no bytes column.
fn kinds(ms: u64) -> String {
    let each = format!(",{ms}.000,{}", ms * 10).repeat(gpu::READ_KINDS.len() - 1);
    format!("{each},{ms}.000")
}

/// The header names each read kind in `gpu::READ_KINDS`' order, ms and bytes, looks in ms.
#[test]
fn the_header_names_every_read_kind() {
    let mut expected = String::new();
    for kind in gpu::READ_KINDS {
        expected.push_str(&format!(",read_{kind}_ms"));
        if kind != "looks" {
            expected.push_str(&format!(",read_{kind}_bytes"));
        }
    }
    assert!(
        HEADER.ends_with(&format!("pipelines{expected}\n")),
        "{HEADER}"
    );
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
             10.000,,2.250,1,1.500,1.000,2.000,3.000,1.000,1.000,1.000,1,2{}\n\
             27.000,17.000,1.000,2,7.000,2.000,4.000,6.000,2.000,2.000,2.000,3,6{}\n\
             44.000,17.000,1.000,0,0.000,0.000,0.000,0.000,0.000,0.000,0.000,0,0{}\n",
            kinds(1),
            kinds(2),
            kinds(0)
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
