#![allow(clippy::expect_used)]

mod support;

#[cfg(windows)]
use std::time::{SystemTime, UNIX_EPOCH};

use support::{fixture_memory, fixture_registry, query};

#[cfg(windows)]
const UNIX_EPOCH_TICKS: u64 = 0x00dc_bffe_ff2b_c000;

fn word(memory: &std::sync::Arc<std::sync::Mutex<Vec<u8>>>, offset: usize, size: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[..size].copy_from_slice(&memory.lock().expect("m")[offset..offset + size]);
    u64::from_le_bytes(bytes)
}

/// The RTC's current tick is the host's UTC time in microseconds from 0001-01-01; a date-time and
/// a tick convert both ways; GetTick checks the date-time; the additions add their unit, hours
/// and days as int32 counts.
// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn rtc_ticks_follow_the_host_clock_and_the_calendar() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x80);
    let rtc = |nid, args| query(&registry, "libSceRtc", nid, args, &memory);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("now")
        .as_micros() as u64;
    assert_eq!(rtc("18B2NS1y9UU", vec![0x1000]), 0);
    let tick = word(&memory, 0, 8);
    assert!(tick >= UNIX_EPOCH_TICKS + now && tick < UNIX_EPOCH_TICKS + now + 5_000_000);
    assert_eq!(rtc("18B2NS1y9UU", vec![0]), 0x7ffe_f9fe);
    assert_eq!(rtc("zO9UL3qIINQ", vec![0]), 0x80b5_0002);
    // 2000-03-01 12:34:56.000007 -> tick -> back.
    {
        let mut bytes = memory.lock().expect("m");
        for (index, field) in [2000u16, 3, 1, 12, 34, 56].into_iter().enumerate() {
            bytes[0x10 + index * 2..0x12 + index * 2].copy_from_slice(&field.to_le_bytes());
        }
        bytes[0x1c..0x20].copy_from_slice(&7u32.to_le_bytes());
    }
    assert_eq!(rtc("8w-H19ip48I", vec![0x1010, 0x1020]), 0);
    let tick = word(&memory, 0x20, 8);
    assert_eq!(tick, UNIX_EPOCH_TICKS + 951_914_096_000_007);
    assert_eq!(rtc("ueega6v3GUw", vec![0x1030, 0x1020]), 0);
    {
        let bytes = memory.lock().expect("m");
        assert_eq!(bytes[0x30..0x40], bytes[0x10..0x20]);
    }
    memory.lock().expect("m")[0x14..0x16].copy_from_slice(&30u16.to_le_bytes());
    memory.lock().expect("m")[0x12..0x14].copy_from_slice(&2u16.to_le_bytes());
    assert_eq!(rtc("8w-H19ip48I", vec![0x1010, 0x1020]), 0x80b5_000a);
    assert_eq!(rtc("NR1J0N7L2xY", vec![0x1040, 0x1020, 0xffff_ffff]), 0);
    assert_eq!(word(&memory, 0x40, 8), tick - 86_400_000_000);
    assert_eq!(rtc("mn-tf4QiFzk", vec![0x1040, 0x1020, 2]), 0);
    assert_eq!(word(&memory, 0x40, 8), tick + 120_000_000);
    assert_eq!(rtc("ZPD1YOKI+Kw", vec![0x1050]), 0);
    assert!(word(&memory, 0x50, 2) >= 2025);
    assert_eq!(rtc("jMNwqYr4R-k", vec![]), 1_000_000);
}

/// The system service reports no event and clear flags; the user service reports the initial
/// user's login once, then NO_EVENT, and refuses both before Initialize and after Terminate.
#[test]
fn service_status_and_events() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    memory.lock().expect("m").fill(0x5a);
    let system = |nid, args| query(&registry, "libSceSystemService", nid, args, &memory);
    assert_eq!(system("rPo6tV8D9bM", vec![0x1000]), 0);
    assert!(
        memory.lock().expect("m")[..136]
            .iter()
            .all(|byte| *byte == 0)
    );
    assert_eq!(system("rPo6tV8D9bM", vec![0]), 0x80a1_0003);
    assert_eq!(system("656LMQSrg6U", vec![0x1000]), 0x80a1_0004);
    assert_eq!(system("Vo5V8KAwCmk", vec![]), 0);
    let user = |nid, args| query(&registry, "libSceUserService", nid, args, &memory);
    assert_eq!(user("yH17Q6NWtVg", vec![0x10a0]), 0x8096_0002);
    assert_eq!(user("j3YMu1MVNNo", vec![0]), 0);
    assert_eq!(user("yH17Q6NWtVg", vec![0x10a0]), 0);
    assert_eq!(word(&memory, 0xa0, 8), 0x1000_0000_0000_0000);
    assert_eq!(user("yH17Q6NWtVg", vec![0x10a0]), 0x8096_0007);
    assert_eq!(user("bwFjS+bX9mA", vec![]), 0);
    assert_eq!(user("bwFjS+bX9mA", vec![]), 0x8096_0002);
}

/// Sysmodule answers from its loads; AppContent opens once, zeroes the boot parameter and lists no
/// additional content; the process clocks advance; `_exit` and `__stack_chk_fail` stop the run by
/// name.
#[test]
fn sysmodule_app_content_and_process_queries() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x80);
    let sysmodule = |nid, args| query(&registry, "libSceSysmodule", nid, args, &memory);
    assert_eq!(sysmodule("fMP5NHUOaMk", vec![0xa4]), 0x805a_1001);
    assert_eq!(sysmodule("g8cM39EUZ6o", vec![0xa4]), 0);
    assert_eq!(sysmodule("fMP5NHUOaMk", vec![0xa4]), 0);
    assert_eq!(sysmodule("fMP5NHUOaMk", vec![0]), 0x805a_1000);
    let app = |nid, args| query(&registry, "libSceAppContent", nid, args, &memory);
    assert_eq!(app("xnd8BJzAxmk", vec![0, 0, 0, 0x1000]), 0x80d9_0001);
    memory.lock().expect("m")[0x40..0x68].fill(0x77);
    assert_eq!(app("R9lA82OraNs", vec![0x1000, 0x1040]), 0);
    assert!(
        memory.lock().expect("m")[0x40..0x68]
            .iter()
            .all(|byte| *byte == 0)
    );
    assert_eq!(app("R9lA82OraNs", vec![0x1000, 0x1040]), 0x80d9_0003);
    memory.lock().expect("m")[0..4].fill(0x77);
    assert_eq!(app("xnd8BJzAxmk", vec![0, 0, 0, 0x1000]), 0);
    assert_eq!(word(&memory, 0, 4), 0);
    let kernel = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    let first = kernel("-2IRUCO--PM", vec![]);
    assert!(kernel("-2IRUCO--PM", vec![]) > first);
    assert!(kernel("fgxnMeTNUtY", vec![]) < first);
    assert_eq!(kernel("jh+8XiK4LeE", vec![]), 0);
    let args = support::QueryArgs {
        integers: vec![3],
        memory: std::sync::Arc::clone(&memory),
    };
    let call = |nid| os::Call {
        backend: os::Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid,
        caller: 0,
        args: &args,
    };
    let exit = registry.call(call("6Z83sYWFlA8")).expect_err("_exit stops");
    assert!(exit.to_string().contains("status 3"), "{exit}");
    let smashed = registry
        .call(call("Ou3iL1abvng"))
        .expect_err("stack check stops");
    assert!(
        smashed.to_string().contains("__stack_chk_fail"),
        "{smashed}"
    );
}
