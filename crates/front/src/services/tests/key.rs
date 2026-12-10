use std::time::Duration;

use input::formats::keyboard;

use crate::model::control::Command;
use crate::services::control::{followup, parse};

fn key(line: &str) -> (u32, bool, Option<Duration>) {
    match parse(line).expect(line) {
        Command::Key {
            key,
            down,
            duration,
        } => (key, down, duration),
        other => panic!("{other:?}"),
    }
}

/// A key goes down by its name, as the keyboard grammar's canonical key, and a timed one comes
/// back up by itself.
#[test]
fn a_timed_key_goes_down_by_its_canonical_key_and_comes_back_up() {
    assert_eq!(
        key("key w~2.5"),
        (u32::from(b'W'), true, Some(Duration::from_millis(2500)))
    );
    assert_eq!(key("key Space"), (0x20, true, None));
    assert_eq!(key("unkey left"), (0x25, false, None));
    let command = parse("key D~1").expect("key");
    let Some((after, Command::Key { key, down, .. })) = followup(&command) else {
        panic!("no release")
    };
    assert_eq!(
        (after, key, down),
        (Duration::from_secs(1), u32::from(b'D'), false)
    );
}

/// A key that drives nothing on the pad, a bad time, or a timed `unkey` is refused.
#[test]
fn a_key_that_drives_no_pad_input_is_refused() {
    for line in ["key f", "key escape", "key w~soon", "unkey w~1", "key"] {
        assert!(parse(line).is_err(), "{line}");
    }
}

/// Every key the grammar names is a key on the Mac keyboard: `control_key` finds its Apple code,
/// and that code maps back to it.
#[test]
fn every_named_key_has_a_mac_key_that_maps_back_to_it() {
    let names = "w a s d i j k l x z c v q e 1 3 space return backspace up down left right";
    for name in names.split(' ') {
        let (canonical, ..) = key(&format!("key {name}"));
        let code = keyboard::apple_code(canonical).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(keyboard::macos(code), Some(canonical), "{name}");
    }
}
