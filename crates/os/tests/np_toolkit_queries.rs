#![allow(clippy::expect_used)]

//! What the NP toolkit and the job manager ask of a console that is signed out, has no network
//! and has no profiler attached.

#[path = "support/title.rs"]
mod title;

use title::Title;

const NP: &str = "libSceNpManager";
const NP_TOOLKIT: &str = "libSceNpManagerForToolkit";
const USER: u64 = 0x1000_0000;
const SIGNED_OUT: u64 = 0x8055_0006;
const NP_INVALID: u64 = 0x8055_0003;
const FAULT: u64 = 0x8002_000e;
const OUT: u64 = 0x1100;
const OUTSIDE: u64 = 0x9_0000;

fn taken(title: &Title) -> Vec<(u64, [u64; 4])> {
    std::mem::take(&mut *title.called.lock().expect("called"))
}

/// The state is "signed out" (1); the online id is 20 cleared bytes and SIGNED_OUT.
#[test]
fn the_account_is_signed_out() {
    let title = Title::new();
    title.put(OUT, &[0xff; 24]);
    assert_eq!(title.call(NP, "eQH7nWPcAgc", &[USER, OUT]), 0);
    assert_eq!(title.get::<8>(OUT), [1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(title.call(NP, "XDncXQIJUSk", &[USER, OUT]), SIGNED_OUT);
    assert_eq!(title.get::<20>(OUT), [0; 20]);
    assert_eq!(title.get::<4>(OUT + 20), [0xff; 4]);
    for nid in ["eQH7nWPcAgc", "XDncXQIJUSk"] {
        assert_eq!(title.call(NP, nid, &[USER, 0]), NP_INVALID);
        assert_eq!(title.call(NP, nid, &[USER, OUTSIDE]), FAULT);
    }
}

/// A synchronous request asks one question, which answers SIGNED_OUT itself.
#[test]
fn a_synchronous_request_answers_signed_out() {
    let title = Title::new();
    let request = title.call(NP, "GpLQDNKICac", &[]);
    assert_eq!(request, 0x2000_0001);
    let check = |request| title.call(NP, "8Z2Jc5GvGDI", &[request, USER]);
    assert_eq!(check(request), SIGNED_OUT);
    assert_eq!(check(request), NP_INVALID, "a used request");
}

/// The toolkit's one state callback is told once; a later function takes its place.
#[test]
fn the_toolkit_is_told_the_state_once() {
    let title = Title::new();
    let register = |function, argument| {
        let arguments = [function, argument];
        title.call(NP_TOOLKIT, "0c7HbXRKUt4", &arguments)
    };
    let check = || title.call(NP_TOOLKIT, "JELHf4xPufo", &[]);
    assert_eq!((check(), taken(&title)), (0, vec![]));
    assert_eq!((register(0x5000, 7), register(0x6000, 8)), (0, 0));
    assert_eq!(check(), 0);
    assert_eq!(taken(&title), [(0x6000, [USER, 1, 8, 0])]);
    assert_eq!((check(), taken(&title)), (0, vec![]));
    assert_eq!((register(0x5000, 7), register(0, 0)), (0, 0));
    assert_eq!((check(), taken(&title)), (0, vec![]));
}

/// A callback is registered until it is removed, whether it has been told or not, and once
/// removed it is not told.
#[test]
fn the_toolkits_state_callback_is_removed_once() {
    let title = Title::new();
    let register = |function| title.call(NP_TOOLKIT, "0c7HbXRKUt4", &[function, 7]);
    let remove = || title.call(NP_TOOLKIT, "YIvqqvJyjEc", &[]);
    let check = || title.call(NP_TOOLKIT, "JELHf4xPufo", &[]);
    const NOT_REGISTERED: u64 = 0x8055_0009;
    assert_eq!(remove(), NOT_REGISTERED);
    assert_eq!(
        (register(0x5000), remove(), remove()),
        (0, 0, NOT_REGISTERED)
    );
    assert_eq!(
        (check(), taken(&title)),
        (0, vec![]),
        "removed before it was told"
    );
    assert_eq!((register(0x5000), check()), (0, 0));
    assert_eq!(taken(&title), [(0x5000, [USER, 1, 7, 0])]);
    assert_eq!((remove(), remove()), (0, NOT_REGISTERED), "told");
    assert_eq!((register(0x5000), register(0)), (0, 0));
    assert_eq!(remove(), NOT_REGISTERED, "a null function registers none");
}

/// The toolkit's connection callbacks work as the plain ones do, in a table of their own.
#[test]
fn the_toolkit_has_its_own_connection_callbacks() {
    const CTL: &str = "libSceNetCtlForNpToolkit";
    let title = Title::new();
    let register = |function, output| title.call(CTL, "wIsKy+TfeLs", &[function, 7, output]);
    assert_eq!(register(0, OUT), 0x8041_2107);
    assert_eq!(register(0x5000, 0), 0x8041_2107);
    assert_eq!((register(0x5000, OUT), register(0x6000, OUT)), (0, 0));
    assert_eq!(title.get::<4>(OUT), [1, 0, 0, 0]);
    assert_eq!(title.call(CTL, "2oUqKR5odGc", &[1]), 0);
    assert_eq!(title.call(CTL, "2oUqKR5odGc", &[1]), 0x8041_2104);
    assert_eq!(title.call("libSceNetCtl", "iQw3iQPhvUQ", &[]), 0);
    assert_eq!(taken(&title), [], "the plain table is empty");
    for expected in [vec![(0x5000, [1, 7, 0, 0])], vec![]] {
        assert_eq!(title.call(CTL, "u5oqtlIP+Fw", &[]), 0);
        assert_eq!(taken(&title), expected);
    }
}

/// With no NAT looked up, everything after the size is cleared.
#[test]
fn there_is_no_nat_information() {
    let title = Title::new();
    let ask = |info| title.call("libSceNetCtl", "JO4yuTuMoKI", &[info]);
    title.put(OUT, &[0xff; 20]);
    assert_eq!(ask(OUT), 0x8002_0016, "another size");
    title.put(OUT, &16u32.to_le_bytes());
    assert_eq!(ask(OUT), 0);
    assert_eq!(title.get::<16>(OUT)[4..], [0; 12]);
    assert_eq!(title.get::<4>(OUT + 16), [0xff; 4]);
    assert_eq!((ask(0), ask(OUTSIDE)), (0x8041_2107, FAULT));
}

/// User events need the service; a null function can be registered but not unregistered.
#[test]
fn user_event_callbacks_need_the_service() {
    const USERS: &str = "libSceUserServiceForNpToolkit";
    let title = Title::new();
    let both =
        |function| ["wuI7c7UNk0A", "spW--yoLQ9o"].map(|nid| title.call(USERS, nid, &[function, 7]));
    assert_eq!(both(0x5000), [0x8096_0002; 2]);
    assert_eq!(title.call("libSceUserService", "j3YMu1MVNNo", &[0]), 0);
    assert_eq!(both(0x5000), [0, 0]);
    assert_eq!(both(0), [0, 0x8096_0005]);
}

/// No profiler is loaded, and the job manager's markers for one change nothing.
#[test]
fn no_profiler_is_attached() {
    let title = Title::new();
    let before = title.get::<0x400>(0x1000);
    assert_eq!(title.call("libSceGnmDriver", "f33OrruQYbM", &[]), 0);
    for nid in ["dnEdyY4+klQ", "KP+TBWGHlgs", "9FowWFMEIM8"] {
        assert_eq!(title.call("libSceRazorCpu", nid, &[OUT, OUT, OUT]), 0);
    }
    assert_eq!(title.get::<0x400>(0x1000), before);
}
