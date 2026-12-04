use std::time::{Duration, Instant};

use super::super::graphics_rate::Kind;
use super::Rows;

fn text(rows: Rows<Vec<u8>>) -> String {
    String::from_utf8(rows.into_inner()).expect("utf-8 rows")
}

/// The start's wall-clock time and the header, then one row per flip: the first has no
/// interval; submits between flips are counted into the next flip's row and start from nothing
/// after it.
#[test]
fn a_row_per_flip_with_its_submits() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let mut rows = Rows::new(Vec::new(), start, 1_700_000_000_123).expect("header");
    rows.add(Kind::Submit, Duration::from_micros(1_500), at(5))
        .expect("submit");
    rows.add(Kind::Flip, Duration::from_micros(2_250), at(10))
        .expect("first flip");
    rows.add(Kind::Submit, Duration::from_millis(3), at(12))
        .expect("submit");
    rows.add(Kind::Submit, Duration::from_millis(4), at(20))
        .expect("submit");
    rows.add(Kind::Flip, Duration::from_millis(1), at(27))
        .expect("second flip");
    rows.add(Kind::Flip, Duration::from_millis(1), at(44))
        .expect("third flip");
    assert_eq!(
        text(rows),
        "#start_unix_ms=1700000000123\n\
         #end_ms,interval_ms,flip_ms,submits,submit_ms\n\
         10.000,,2.250,1,1.500\n\
         27.000,17.000,1.000,2,7.000\n\
         44.000,17.000,1.000,0,0.000\n"
    );
}

/// Submits with no flip after them write nothing.
#[test]
fn submits_alone_write_no_row() {
    let start = Instant::now();
    let mut rows = Rows::new(Vec::new(), start, 5).expect("header");
    rows.add(Kind::Submit, Duration::from_millis(2), start)
        .expect("submit");
    assert_eq!(
        text(rows),
        "#start_unix_ms=5\n#end_ms,interval_ms,flip_ms,submits,submit_ms\n"
    );
}
