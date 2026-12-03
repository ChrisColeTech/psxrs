use front::model::actions::{Action, CaptureKind, key};

#[test]
fn help_dismissal_keys_are_consumed_without_parent_quit() {
    use front::model::actions::dismiss_help;
    for key in [0x1b, 0x70, 0x08] {
        assert!(dismiss_help(key, false));
        assert!(!dismiss_help(key, true));
    }
    assert!(!dismiss_help(b'X' as u16, false));
}

#[test]
fn each_host_key_fires_once_per_physical_press_including_alt_enter() {
    for (code, system, action) in [
        (0x70, false, Action::Help),
        (0x72, false, Action::Capture(CaptureKind::Game, None)),
        (0x73, false, Action::Cap(None)),
        (0x74, false, Action::Diagnostics),
        (0x75, false, Action::Cheats),
        (0x76, false, Action::Record),
        (
            0x77,
            false,
            Action::Capture(CaptureKind::FullResolution, None),
        ),
        (0x7a, false, Action::Fullscreen(None)),
        (0x0d, true, Action::Fullscreen(None)),
    ] {
        let mut effects = 0;
        for repeat in [false, true, true, true] {
            if let Some(observed) = key(code, system, repeat) {
                assert_eq!(observed, action);
                effects += 1;
            }
        }
        assert_eq!(effects, 1, "{code:#x}");
        assert_eq!(key(code, system, false), Some(action));
    }
    assert_eq!(key(0x73, true, false), None, "Alt+F4 belongs to Win32");
    for keycode in [0x71, 0x78, 0x79, 0x7b] {
        assert_eq!(key(keycode, false, false), None);
    }
}
