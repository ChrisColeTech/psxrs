#![allow(clippy::expect_used)]

//! The dialogs GTA VI links: sign-in and web browser (AnyPS5's life of each library; an open
//! stops by name), the message dialog under its PS5 library name, the commerce dialog's open
//! and the PlayStation Store icon.

#[allow(dead_code)]
mod support;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

#[test]
fn sign_in_and_browser_dialogs_start_end_and_never_open() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x100));
    let signin = |nid, integers| query(&registry, "libSceSigninDialog", nid, integers, &memory);
    let web = |nid, integers| query(&registry, "libSceWebBrowserDialog", nid, integers, &memory);
    let opened = |library, nid| {
        let args = QueryArgs {
            integers: vec![0x1000],
            memory: std::sync::Arc::clone(&memory),
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: library,
            nid,
            caller: 0,
            args: &args,
        };
        registry.call(call).is_err()
    };
    assert_eq!(signin("JlpJVoRWv7U", vec![0x1000]), 0x80b8_0003);
    assert_eq!(signin("Bw31liTFT3A", vec![]), 0);
    assert_eq!(signin("mlYGfmqE3fQ", vec![]), 0);
    assert_eq!(signin("mlYGfmqE3fQ", vec![]), 0x80b8_0004);
    assert_eq!(signin("Bw31liTFT3A", vec![]), 1);
    assert_eq!(signin("JlpJVoRWv7U", vec![0]), 0x80b8_000d);
    assert!(opened("libSceSigninDialog", "JlpJVoRWv7U"));
    assert_eq!(signin("LXlmS6PvJdU", vec![]), 0);
    assert_eq!(signin("LXlmS6PvJdU", vec![]), 0x80b8_0003);

    assert_eq!(web("vCaW0fgVQmc", vec![0]), 0x80b8_000d);
    assert_eq!(web("vCaW0fgVQmc", vec![0x1000]), 0x80b8_0003);
    assert_eq!(web("jqb7HntFQFc", vec![]), 0);
    assert_eq!(web("PSK+Eik919Q", vec![]), 0x80b8_000b);
    assert_eq!(web("vCaW0fgVQmc", vec![0x1000]), 0x80b8_0005);
    assert!(opened("libSceWebBrowserDialog", "FraP7debcdg"));
    assert_eq!(web("ocHtyBwHfys", vec![]), 0);

    // The PS5 message dialog needs the system's dialog service first, as the PS4 one does.
    let message =
        |nid, integers| query(&registry, "libSceMsgDialog.native", nid, integers, &memory);
    assert_eq!(message("lDqxaY1UbEo", vec![]), 0x80b8_0001);
    assert_eq!(message("6fIC3XKt2k0", vec![]), 0);

    let commerce = |nid, integers| query(&registry, "libSceNpCommerce", nid, integers, &memory);
    assert_eq!(commerce("DHmwsa6S8Tc", vec![1]), 0);
    assert_eq!(commerce("dsqCVsNM0Zg", vec![]), 0);
    assert_eq!(commerce("DfSCDRA3EjY", vec![0]), 0x80b8_000d);
    assert!(opened("libSceNpCommerce", "DfSCDRA3EjY"));
}
