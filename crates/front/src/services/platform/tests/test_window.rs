use super::*;

/// Every key message is dropped, Escape and the F-keys too; WM_SYSKEYDOWN only for keys other
/// than F4 (Alt+F4 closes the window).
#[test]
fn every_key_is_dropped_but_alt_f4() {
    for key in 0..=255usize {
        for message in [
            WM_KEYDOWN,
            WM_KEYUP,
            WM_SYSKEYUP,
            WM_CHAR,
            WM_SYSCHAR,
            WM_DEADCHAR,
            WM_SYSDEADCHAR,
        ] {
            assert!(drops(message, key), "{message:#x} {key}");
        }
        assert_eq!(
            drops(WM_SYSKEYDOWN, key),
            key != usize::from(VK_F4),
            "{key}"
        );
    }
    assert!(drops(WM_INPUT, 0));
}

/// Every client mouse message is dropped: moves, buttons and wheels.
#[test]
fn every_client_mouse_message_is_dropped() {
    for message in WM_MOUSEFIRST..=WM_MOUSELAST {
        assert!(drops(message, 0), "{message:#x}");
    }
    for message in [
        WM_LBUTTONDOWN,
        WM_RBUTTONUP,
        WM_XBUTTONDBLCLK,
        WM_MOUSEWHEEL,
    ] {
        assert!(drops(message, 0), "{message:#x}");
    }
}

/// The frame, caption, window commands, z-order and activation are Windows' own: dragging,
/// minimising and clicking the window work as in normal play.
#[test]
fn the_window_s_own_handling_is_untouched() {
    for message in [
        WM_NCLBUTTONDOWN,
        WM_NCLBUTTONDBLCLK,
        WM_NCHITTEST,
        WM_SYSCOMMAND,
        WM_MOUSEACTIVATE,
        WM_WINDOWPOSCHANGING,
        WM_ACTIVATE,
        WM_SETFOCUS,
        WM_CLOSE,
        WM_PAINT,
        WM_TIMER,
        WM_SIZE,
    ] {
        assert!(!drops(message, 0), "{message:#x}");
    }
}

/// The window is the same as normal play's.
#[test]
fn a_test_run_window_has_the_normal_styles() {
    assert_eq!(styles(true), styles(false));
    assert_eq!(styles(true), (0, WS_OVERLAPPEDWINDOW));
}
