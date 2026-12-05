//! The flags parse, and which of them run without a window.

use super::*;
#[test]
fn flags_parse() {
    let o = parse_from([
        "psxrs",
        "--library",
        "l.json",
        "--select-title",
        "Tetris",
        "--build",
        "--screenshot-delay",
        "50",
    ])
    .unwrap();
    assert_eq!(o.library.as_deref(), Some("l.json"));
    assert_eq!(o.select_title.as_deref(), Some("Tetris"));
    assert_eq!(o.screenshot_delay, 50);
    assert!(o.build && o.headless());
    let o = parse_from([
        "psxrs",
        "--demo",
        "--show-properties",
        "--properties-tab",
        "2",
    ])
    .unwrap();
    assert!(o.demo && o.show_properties && !o.headless());
    assert_eq!(o.properties_tab, 2);
    assert!(parse_from(["psxrs", "--bogus"]).is_err());
    // what psxrs cannot do has no flag
    for gone in [
        "--build-web",
        "--install-dlc",
        "--nxrs-build",
        "--engine",
        "--migrate-builds",
    ] {
        assert!(parse_from(["psxrs", gone, "x"]).is_err(), "{gone}");
    }
}

/// `--record` opens the window (it is a capture of the window, never headless).
#[test]
fn record_takes_a_folder_and_keeps_the_window() {
    let o = parse_from(["psxrs", "--record", "rec", "--select-title", "Tetris"]).unwrap();
    assert_eq!(o.record.as_deref(), Some("rec"));
    assert!(!o.headless());
    assert!(parse_from(["psxrs", "--record"]).is_err());
}

/// The capture openers: a named window, the Add game window for a package.
#[test]
fn show_window_takes_known_names() {
    let o = parse_from(["psxrs", "--show-window", "remove", "--show-add", "t.pkg"]).unwrap();
    assert_eq!(o.show_window.as_deref(), Some("remove"));
    assert_eq!(o.show_add.as_deref(), Some("t.pkg"));
    assert!(!o.headless());
    assert!(parse_from(["psxrs", "--show-window", "nothing"]).is_err());
    assert!(parse_from(["psxrs", "--show-window", "play"]).is_err());
}
