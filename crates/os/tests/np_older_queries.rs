#![allow(clippy::expect_used)]

//! NP's older state callback, and the comparison of two online ids.

#[path = "support/title.rs"]
mod title;

use title::Title;

const NP: &str = "libSceNpManager";
const REGISTER: &str = "VfRSmPmj8Q8";
const UNREGISTER: &str = "mjjTXh+NHWY";
const REGISTER_A: &str = "qQJfO8HAiaY";
const CHECK: &str = "3Zl8BePTh9Y";
const USER: u64 = 0x1000_0000;
const INVALID: u64 = 0x8055_0003;
const ALREADY_REGISTERED: u64 = 0x8055_0008;
const NOT_REGISTERED: u64 = 0x8055_0009;

fn taken(title: &Title) -> Vec<(u64, [u64; 4])> {
    std::mem::take(&mut *title.called.lock().expect("called"))
}

#[test]
fn the_older_callback_is_told_once_and_before_the_others() {
    let title = Title::new();
    let np = |nid: &str, arguments: &[u64]| title.call(NP, nid, arguments);
    assert_eq!(np(UNREGISTER, &[]), NOT_REGISTERED);
    assert_eq!(np(REGISTER, &[0, 7]), INVALID);
    assert_eq!(np(REGISTER_A, &[0x6000, 8]), 1);
    assert_eq!(np(REGISTER, &[0x5000, 7]), 0);
    assert_eq!(np(REGISTER, &[0x5000, 9]), ALREADY_REGISTERED);
    assert_eq!(np(REGISTER, &[0, 9]), INVALID, "before the other check");
    assert_eq!(np(CHECK, &[]), 0);
    let told = [(0x5000, [USER, 1, 0, 7]), (0x6000, [USER, 1, 8, 0])];
    assert_eq!(taken(&title), told);
    assert_eq!((np(CHECK, &[]), taken(&title)), (0, vec![]), "once");

    assert_eq!(np(UNREGISTER, &[]), 0);
    assert_eq!(np(UNREGISTER, &[]), NOT_REGISTERED);
    assert_eq!(np(REGISTER, &[0x7000, 1]), 0, "free again");
    assert_eq!((np(UNREGISTER, &[]), np(CHECK, &[])), (0, 0));
    assert_eq!(taken(&title), [], "removed before it was told");
    assert_eq!((np(REGISTER, &[0x7000, 1]), np(CHECK, &[])), (0, 0));
    assert_eq!(taken(&title), [(0x7000, [USER, 1, 0, 1])]);
}

#[test]
fn online_ids_are_compared_by_their_names() {
    const FIRST: u64 = 0x1100;
    const SECOND: u64 = 0x1200;
    const NOT_MATCH: u64 = 0x8055_0609;
    let title = Title::new();
    let compare = |first: &[u8; 20], second: &[u8; 20]| {
        title.put(FIRST, first);
        title.put(SECOND, second);
        title.call("libSceNpCommon", "dj+O5aD2a0Q", &[FIRST, SECOND])
    };
    let name = b"Player_1\0\0\0\0\0\0\0\0\0\0\0\0";
    assert_eq!(compare(name, name), 0);
    assert_eq!(title.get::<20>(FIRST), *name, "nothing is written");
    assert_eq!(compare(&[0; 20], &[0; 20]), 0, "signed out");
    assert_eq!(compare(name, b"Player_1\0rest\0\0\0\0\0\0\0"), 0);
    assert_eq!(
        compare(name, b"player_1\0\0\0\0\0\0\0\0\0\0\0\0"),
        NOT_MATCH
    );
    assert_eq!(compare(name, &[0; 20]), NOT_MATCH);
    // sixteen characters, and what follows them
    assert_eq!(compare(b"sixteen_letters_aaaa", b"sixteen_letters_bbbb"), 0);
    assert_eq!(
        compare(b"sixteen_letters_aaaa", b"sixteen_letters-aaaa"),
        NOT_MATCH
    );
    for arguments in [[0, SECOND], [FIRST, 0], [FIRST, 0x9_0000]] {
        let code = title.call("libSceNpCommon", "dj+O5aD2a0Q", &arguments);
        assert_eq!(code, INVALID);
    }
}
