#![allow(clippy::expect_used)]

//! `sceRtcParseDateTime`, `sceRtcFormatRFC2822` and `sceRtcGetDayOfWeek`: what is settled, and
//! that everything the references differ on stops by name and writes nothing.

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry, Value};
use support::{QueryArgs, fixture_memory, fixture_registry};

const PARSE: &str = "NxEI1KByvCI";
const FORMAT: &str = "eiuobaF-hK4";
const DAY_OF_WEEK: &str = "CyIK-i4XdgQ";
const TICK: u64 = 0x1008;
const TEXT: u64 = 0x1040;
const BAD_PARSE: u64 = 0x80b5_0007;
const INVALID_POINTER: u64 = 0x80b5_0002;
const EPOCH: u64 = 0x00dc_bffe_ff2b_c000;
/// 2024-02-29 12:34:56 UTC, a Thursday.
const LEAP_DAY: u64 = EPOCH + 1_709_210_096 * 1_000_000;
const MINUTE: i64 = 60_000_000;
/// What is in the tick before each call.
const BEFORE: u64 = 1 << 40;

fn call(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    nid: &str,
    integers: &[u64],
) -> Result<u64, String> {
    let args = QueryArgs {
        integers: integers.to_vec(),
        memory: Arc::clone(memory),
    };
    let answer = registry.call(Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libSceRtc",
        nid,
        caller: 0x4000,
        args: &args,
    });
    match answer.map_err(|error| error.to_string())? {
        Value::Integer(value) => Ok(value),
        Value::Float(_) => Err("a float".to_owned()),
    }
}

/// The answer and the tick afterwards.
fn parse_at(text: &str, output: u64, input: u64) -> (Result<u64, String>, u64) {
    let memory = fixture_memory(0x400);
    {
        let mut bytes = memory.lock().expect("memory");
        bytes[8..16].copy_from_slice(&BEFORE.to_le_bytes());
        bytes[0x40..0x40 + text.len()].copy_from_slice(text.as_bytes());
    }
    let answer = call(&fixture_registry(), &memory, PARSE, &[output, input]);
    let bytes = memory.lock().expect("memory");
    (
        answer,
        u64::from_le_bytes(bytes[8..16].try_into().expect("tick")),
    )
}

fn parses(cases: &[(&str, u64, i64)]) {
    for (text, from, minutes) in cases {
        let wanted = from.wrapping_add_signed(minutes * MINUTE);
        assert_eq!(parse_at(text, TICK, TEXT), (Ok(0), wanted), "{text}");
    }
}

#[test]
fn each_settled_form_is_read_and_its_zone_subtracted() {
    let half = LEAP_DAY + 500_000;
    let psp = EPOCH + 1_284_966_735 * 1_000_000; // 2010-09-20 07:12:15
    parses(&[
        // pspautotests' expected results
        ("2010-09-20T07:12:15.00Z", psp, 0),
        ("2010-09-20T07:12:15.00+01:00", psp, -60),
        ("2010-09-20T07:12:15Z", psp, 0),
        ("Mon, 20 Sep 2010 07:12:15 +0000", psp, 0),
        ("Monday, 20 Sep 2010 07:12:15 +0000", psp, 0),
        // a PS5's: the tick that was there, moved by the zone
        ("2024-02-29T12:34:60-01:00", BEFORE, 60),
        ("2024-02-29T12:34:56.5+23:59", half, -1439),
        ("2024-02-29T12:34:56.5000009-00:30 and more", half, 30),
        ("Thu, 29 Feb 2024 12:34:56", LEAP_DAY, 0),
        ("Thu, 29 Feb 2024 12:34:56 GMT", LEAP_DAY, 0),
        ("Thu, 29 Feb 2024 12:34:56 UT", LEAP_DAY, 0),
        ("Thu, 29 Feb 2024 12:34:56 UTC", LEAP_DAY, 0),
        ("Thu, 29 Feb 2024 12:34:56 Z", LEAP_DAY, 0),
        ("Thu, 29 Feb 2024 12:34:56 +0130", LEAP_DAY, -90),
        ("Thu, 29 Feb 2024 12:34:56 -0130", LEAP_DAY, 90),
        ("Thu Feb 29 12:34:56 2024", LEAP_DAY, 0),
        ("Thu Jan  1 00:00:00 1970\n", EPOCH, 0),
    ]);
}

#[test]
fn a_text_that_no_form_fits_is_refused_and_writes_nothing() {
    for (text, code) in [
        // pspautotests' expected failures
        ("2010-09-20T07:12:15", BAD_PARSE),
        ("2010-09-20 07:12:15Z", BAD_PARSE),
        ("today", BAD_PARSE),
        ("07:12:15", BAD_PARSE),
        ("2010-09-20", BAD_PARSE),
        ("Mon, 30 Jan 2012", BAD_PARSE),
        ("30 Jan 2012 02:12:15 +0000", BAD_PARSE),
        ("Mon,  30  Jan  2012  02:12:15  +0000", BAD_PARSE),
        ("", BAD_PARSE),
        ("2024-02-29T12:34:56+0130", BAD_PARSE),
        ("Thu, 29 Feb 2024 12:34:56 (UTC)", BAD_PARSE),
        ("Thu, 29 Feb 2024 26:00:00 GMT", BAD_PARSE),
        ("Thu, 29 Sept 2024 12:34:56 GMT", BAD_PARSE),
        ("Thu Feb 29 12:34 2024", BAD_PARSE),
        ("0000-01-01T00:00:00Z", 0x80b5_0008),
        ("2024-13-01T00:00:00Z", 0x80b5_0009),
        ("2023-02-29T00:00:00Z", 0x80b5_000a),
        ("2024-02-29T24:00:00Z", 0x80b5_000b),
        ("2024-02-29T12:60:00Z", 0x80b5_000c),
        ("2024-02-29T12:34:61Z", 0x80b5_000d),
    ] {
        let found = parse_at(text, TICK, TEXT);
        assert_eq!(found, (Ok(code), BEFORE), "{text}");
    }
    let good = "1970-01-01T00:00:00Z";
    for (output, input) in [(0, TEXT), (TICK, 0), (TICK, 0x9000), (0x9000, TEXT)] {
        let found = parse_at(good, output, input);
        assert_eq!(found, (Ok(INVALID_POINTER), BEFORE));
    }
}

#[test]
fn what_the_references_differ_on_stops_by_name_and_writes_nothing() {
    for (text, form) in [
        (" 2024-02-29T12:34:56Z", "blanks in front"),
        ("2024-02-29t12:34:56Z", "lower-case"),
        ("2024-02-29T12:34:56z", "lower-case"),
        ("2024-02-29T12:34:56+24:00", "past 23:59"),
        ("thu, 29 Feb 2024 12:34:56 GMT", "another case"),
        ("Thu 29 Feb 2024 12:34:56 GMT", "between"),
        ("Thu,29 Feb 2024 12:34:56 GMT", "between"),
        ("Thu, 9 Feb 2024 12:34:56 GMT", "one digit"),
        ("Thu, 29-Feb-2024 12:34:56 GMT", "hyphens"),
        ("Thu, 29 February 2024 12:34:56 GMT", "whole month"),
        ("Thu, 29 Feb 24 12:34:56 GMT", "two digits"),
        ("Thu, 29 Feb 2024 12:34 ", "without seconds"),
        ("Thu, 29 Feb 2024 12:34:56 ", "blank time zone"),
        ("Thu, 29 Feb 2024 12:34:56 EST", "name or letter"),
        ("Thu, 29 Feb 2024 12:34:56 B", "name or letter"),
        ("Thu, 29 Feb 2024 12:34:56 GMT+1", "name or letter"),
        ("Thu, 29 Feb 2024 12:34:56 +01:30", "bad digits"),
        ("Thu, 29 Feb 2024 12:34:56 +0060", "past 23:59"),
        ("Thu, 29 Feb 2024 12:34:567", "after the time"),
        ("Thu, 29 Feb 2023 12:34:56 GMT", "not valid"),
        ("Thu Feb 29 12:34:60 2024", "not valid"),
        ("Thu, Feb 29 12:34:56 2024", "between"),
        ("Thursday Feb 29 12:34:56 2024", "whole weekday"),
        ("Thu Feb 29 1:34:56 2024", "one digit"),
    ] {
        let (answer, tick) = parse_at(text, TICK, TEXT);
        let error = answer.expect_err(text);
        let named = error.contains("sceRtcParseDateTime") && error.contains(form);
        assert!(named && tick == BEFORE, "{text}: {error}");
    }
}

#[test]
fn rfc_2822_text_is_the_local_time_and_its_zone() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x400);
    let format = |tick: u64, zone: i32| {
        let mut bytes = memory.lock().expect("memory");
        bytes.fill(0xa5);
        bytes[8..16].copy_from_slice(&tick.to_le_bytes());
        drop(bytes);
        let zone = u64::from(zone as u32);
        call(&registry, &memory, FORMAT, &[TEXT, TICK, zone])
    };
    let text = || {
        let bytes = memory.lock().expect("memory");
        assert_eq!((bytes[0x40 + 31], bytes[0x40 + 32]), (0, 0xa5));
        String::from_utf8(bytes[0x40..0x40 + 31].to_vec()).expect("text")
    };
    for (zone, wanted) in [
        (0, "Thu, 29 Feb 2024 12:34:56 +0000"),
        (90, "Thu, 29 Feb 2024 14:04:56 +0130"),
        (-90, "Thu, 29 Feb 2024 11:04:56 -0130"),
        (1439, "Fri, 01 Mar 2024 12:33:56 +2359"),
    ] {
        assert_eq!(format(LEAP_DAY, zone), Ok(0));
        assert_eq!(text(), wanted);
        assert_eq!(parse_at(wanted, TICK, TEXT), (Ok(0), LEAP_DAY), "and back");
    }
    for (tick, zone) in [
        (LEAP_DAY, 1440),
        (LEAP_DAY, -1440),
        (LEAP_DAY, -30),
        (LEAP_DAY, 65),
        (0, 0),
        (u64::MAX, 60),
    ] {
        let error = format(tick, zone).expect_err("unsettled");
        assert!(error.contains("sceRtcFormatRFC2822"), "{error}");
        assert_eq!(memory.lock().expect("memory")[0x40], 0xa5);
    }
    let null = call(&registry, &memory, FORMAT, &[0, TICK, 0]);
    assert_eq!(null, Ok(INVALID_POINTER));
    assert_eq!(call(&registry, &memory, FORMAT, &[TEXT, 0, 0]), Ok(0));
    assert!(text().ends_with(" +0000"), "the time now");
}

#[test]
fn the_day_of_the_week_is_checked_in_order_and_starts_on_sunday() {
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let day = |year: i32, month: i32, day: i32| {
        let fields = [year, month, day].map(|field| u64::from(field as u32));
        call(&registry, &memory, DAY_OF_WEEK, &fields)
    };
    for (date, wanted) in [
        ((1, 1, 1), 1),
        ((1970, 1, 1), 4),
        ((2000, 2, 29), 2),
        ((2024, 2, 29), 4),
        ((2024, 3, 3), 0),
        ((9999, 12, 31), 5),
        ((0, 0, 0), 0x80b5_0008),
        ((-1, 1, 1), 0x80b5_0008),
        ((2024, 0, 40), 0x80b5_0009),
        ((2024, 13, 1), 0x80b5_0009),
        ((2024, -1, 1), 0x80b5_0009),
        ((2023, 2, 29), 0x80b5_000a),
        ((2024, 1, 0), 0x80b5_000a),
        ((2024, 1, 70_000), 0x80b5_000a),
    ] {
        assert_eq!(day(date.0, date.1, date.2), Ok(wanted), "{date:?}");
    }
    let error = day(10_000, 1, 1).expect_err("depends on the SDK");
    assert!(error.contains("sceRtcGetDayOfWeek"), "{error}");
}
