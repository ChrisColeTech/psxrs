#![allow(clippy::expect_used)]

//! The libSceRtc conversions a PS5 title imports: the zoned current clock, time_t both ways,
//! and RFC 3339 text both ways.

mod support;

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use support::{fixture_memory, fixture_registry, query};

const CLOCK: &str = "8lfvnRMqwEM";
const GET_TIME_T: &str = "BtqmpTRXHgk";
const SET_TIME_T: &str = "bDEVVP4bTjQ";
const FORMAT: &str = "WJ3rqFwymew";
const PARSE: &str = "99bMGglFW3I";
const GET_TICK: &str = "8w-H19ip48I";
const UNINITIALIZED: u64 = 0x7ffe_f9fe;
const INVALID_POINTER: u64 = 0x80b5_0002;
const INVALID_VALUE: u64 = 0x80b5_0003;
const INVALID_MONTH: u64 = 0x80b5_0009;
const UNIX_EPOCH_TICKS: u64 = 0x00dc_bffe_ff2b_c000;
/// 2000-03-01 12:34:56 UTC as a time_t.
const SECONDS: u64 = 951_914_096;
const TICK: u64 = UNIX_EPOCH_TICKS + SECONDS * 1_000_000 + 789_000;
const DATE: u64 = 0x1010;
const WORD: u64 = 0x1020;
const TEXT: u64 = 0x1040;

type Memory = Arc<Mutex<Vec<u8>>>;

fn word(memory: &Memory, address: u64) -> u64 {
    let at = (address - 0x1000) as usize;
    u64::from_le_bytes(
        memory.lock().expect("m")[at..at + 8]
            .try_into()
            .expect("u64"),
    )
}

fn put(memory: &Memory, address: u64, bytes: &[u8]) {
    let at = (address - 0x1000) as usize;
    memory.lock().expect("m")[at..at + bytes.len()].copy_from_slice(bytes);
}

fn fields(memory: &Memory, address: u64) -> [u16; 6] {
    let at = (address - 0x1000) as usize;
    let bytes = memory.lock().expect("m");
    std::array::from_fn(|index| {
        u16::from_le_bytes([bytes[at + index * 2], bytes[at + index * 2 + 1]])
    })
}

fn text(memory: &Memory, address: u64) -> String {
    let at = (address - 0x1000) as usize;
    let bytes = memory.lock().expect("m");
    let end = bytes[at..].iter().position(|byte| *byte == 0).expect("nul");
    String::from_utf8(bytes[at..at + end].to_vec()).expect("text")
}

#[test]
fn time_t_converts_both_ways_and_checks_its_input() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let rtc = |nid, args| query(&registry, "libSceRtc", nid, args, &memory);
    assert_eq!(rtc(SET_TIME_T, vec![DATE, SECONDS]), 0);
    assert_eq!(fields(&memory, DATE), [2000, 3, 1, 12, 34, 56]);
    assert_eq!(rtc(GET_TIME_T, vec![DATE, WORD]), 0);
    assert_eq!(word(&memory, WORD), SECONDS);
    // The epoch itself, and a date before it (seconds stop at 0).
    assert_eq!(rtc(SET_TIME_T, vec![DATE, 0]), 0);
    assert_eq!(fields(&memory, DATE), [1970, 1, 1, 0, 0, 0]);
    put(&memory, DATE, &1969u16.to_le_bytes());
    assert_eq!(rtc(GET_TIME_T, vec![DATE, WORD]), 0);
    assert_eq!(word(&memory, WORD), 0);
    // A bad month is named; nulls are the pointer error; a negative or huge time is refused.
    put(&memory, DATE + 2, &13u16.to_le_bytes());
    put(&memory, WORD, &7u64.to_le_bytes());
    assert_eq!(rtc(GET_TIME_T, vec![DATE, WORD]), INVALID_MONTH);
    assert_eq!(word(&memory, WORD), 7);
    assert_eq!(rtc(GET_TIME_T, vec![0, WORD]), INVALID_POINTER);
    assert_eq!(rtc(GET_TIME_T, vec![DATE, 0]), INVALID_POINTER);
    assert_eq!(rtc(SET_TIME_T, vec![0, SECONDS]), INVALID_POINTER);
    assert_eq!(rtc(SET_TIME_T, vec![DATE, u64::MAX]), INVALID_VALUE);
    assert_eq!(rtc(SET_TIME_T, vec![DATE, 1 << 60]), INVALID_VALUE);
    // Year 10000 has no date-time.
    assert_eq!(rtc(SET_TIME_T, vec![DATE, 253_402_300_800]), INVALID_VALUE);
    assert_eq!(rtc(SET_TIME_T, vec![DATE, 253_402_300_799]), 0);
    assert_eq!(fields(&memory, DATE), [9999, 12, 31, 23, 59, 59]);
}

#[test]
fn the_current_clock_is_the_host_time_moved_by_the_zone() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let rtc = |nid, args| query(&registry, "libSceRtc", nid, args, &memory);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("now")
        .as_secs();
    for (zone, shift) in [(0u64, 0i64), (90, 5400), (0xffff_fed4, -18_000)] {
        assert_eq!(rtc(CLOCK, vec![DATE, zone]), 0);
        assert_eq!(rtc(GET_TIME_T, vec![DATE, WORD]), 0);
        let seconds = word(&memory, WORD) as i64 - shift;
        assert!((now as i64..now as i64 + 5).contains(&seconds), "{zone}");
    }
    assert_eq!(rtc(CLOCK, vec![0, 0]), UNINITIALIZED);
    // A zone that leaves the calendar (before year 1) is refused and writes nothing.
    put(&memory, DATE, &[0xee; 16]);
    assert_eq!(rtc(CLOCK, vec![DATE, 0x8000_0000]), INVALID_VALUE);
    assert_eq!(fields(&memory, DATE)[0], 0xeeee);
}

#[test]
fn rfc3339_text_is_formatted_with_hundredths_and_the_zone() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let rtc = |nid, args| query(&registry, "libSceRtc", nid, args, &memory);
    put(&memory, WORD, &TICK.to_le_bytes());
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 0]), 0);
    assert_eq!(text(&memory, TEXT), "2000-03-01T12:34:56.78Z");
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 330]), 0);
    assert_eq!(text(&memory, TEXT), "2000-03-01T18:04:56.78+05:30");
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 0xffff_fe20]), 0);
    assert_eq!(text(&memory, TEXT), "2000-03-01T04:34:56.78-08:00");
    // A null tick is now.
    assert_eq!(rtc(FORMAT, vec![TEXT, 0, 0]), 0);
    let year: u32 = text(&memory, TEXT)[..4].parse().expect("year");
    assert!(year >= 2025);
    assert_eq!(rtc(FORMAT, vec![0, WORD, 0]), INVALID_POINTER);
    // A zone that takes the time before year 1 is refused, the text left alone.
    put(&memory, WORD, &60_000_000u64.to_le_bytes());
    put(&memory, TEXT, b"untouched\0");
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 0xffff_fffe]), INVALID_VALUE);
    assert_eq!(text(&memory, TEXT), "untouched");
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 0xffff_ffff]), 0);
    assert_eq!(text(&memory, TEXT), "0001-01-01T00:00:00.00-00:01");
}

#[test]
fn rfc3339_text_is_parsed_to_a_utc_tick() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let rtc = |nid, args| query(&registry, "libSceRtc", nid, args, &memory);
    let parse = |input: &str| {
        put(&memory, WORD, &1u64.to_le_bytes());
        put(&memory, TEXT, input.as_bytes());
        put(&memory, TEXT + input.len() as u64, &[0]);
        (rtc(PARSE, vec![WORD, TEXT]), word(&memory, WORD))
    };
    let whole = TICK - 789_000;
    assert_eq!(parse("2000-03-01T12:34:56Z"), (0, whole));
    assert_eq!(parse("2000-03-01T12:34:56"), (0, whole));
    assert_eq!(parse("2000-03-01T12:34:56.789Z"), (0, TICK));
    assert_eq!(parse("2000-03-01T12:34:56.7890004Z"), (0, TICK));
    assert_eq!(parse("2000-03-01T18:04:56.789+05:30"), (0, TICK));
    assert_eq!(parse("2000-03-01T04:34:56.789-08:00"), (0, TICK));
    assert_eq!(parse(" 2000- 3-+1T12:34:56Z"), (0, whole));
    // The formatter's own output parses back to the hundredth.
    put(&memory, WORD, &TICK.to_le_bytes());
    assert_eq!(rtc(FORMAT, vec![TEXT, WORD, 330]), 0);
    assert_eq!(rtc(PARSE, vec![WORD, TEXT]), 0);
    assert_eq!(word(&memory, WORD), TICK - 9_000);
    // Refusals before the date-time is known write nothing.
    assert_eq!(parse("2000/03/01T12:34:56Z"), (INVALID_VALUE, 1));
    assert_eq!(parse("2000-03-01 12:34:56Z"), (INVALID_VALUE, 1));
    assert_eq!(parse("2000-03-01T12:34"), (INVALID_VALUE, 1));
    assert_eq!(parse(""), (INVALID_VALUE, 1));
    assert_eq!(parse("2000-13-01T12:34:56Z"), (INVALID_MONTH, 1));
    // A bad zone fails after the local tick is stored.
    assert_eq!(parse("2000-03-01T12:34:56x"), (INVALID_VALUE, whole));
    assert_eq!(parse("2000-03-01T12:34:56+0530"), (INVALID_VALUE, whole));
    assert_eq!(parse("2000-03-01T12:34:56+05"), (INVALID_VALUE, whole));
    // A zone that takes the time before tick 0.
    assert_eq!(parse("0001-01-01T00:00:00+00:01"), (INVALID_VALUE, 0));
    assert_eq!(rtc(PARSE, vec![0, TEXT]), INVALID_POINTER);
    assert_eq!(rtc(PARSE, vec![WORD, 0]), INVALID_POINTER);
    // The date-time written by a tick round trip agrees with the parse.
    put(&memory, WORD, &whole.to_le_bytes());
    assert_eq!(rtc(SET_TIME_T, vec![DATE, SECONDS]), 0);
    assert_eq!(rtc(GET_TICK, vec![DATE, WORD + 8]), 0);
    assert_eq!(word(&memory, WORD + 8), whole);
}
