use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F4;

use super::*;

const CLOSE: usize = HTCLOSE as usize;
const CAPTION: usize = HTCAPTION as usize;

/// Every key, Escape and the F-keys too, is dropped before the code that would act on it.
#[test]
fn no_key_does_anything_but_alt_f4() {
    for key in 0..=255usize {
        for message in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYUP, WM_CHAR, WM_SYSCHAR] {
            assert_eq!(rule(message, key), Rule::Answer(0), "{message:#x} {key}");
        }
        let expected = match key == usize::from(VK_F4) {
            true => Rule::Windows,
            false => Rule::Answer(0),
        };
        assert_eq!(rule(WM_SYSKEYDOWN, key), expected, "{key}");
    }
}

#[test]
fn a_click_never_activates_and_only_the_close_button_works() {
    let refused = Rule::Answer(MA_NOACTIVATE as LRESULT);
    assert_eq!(rule(WM_MOUSEACTIVATE, 0), refused);
    assert_eq!(rule(WM_POINTERACTIVATE, 0), refused);
    for message in [WM_LBUTTONDOWN, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WM_XBUTTONUP] {
        assert_eq!(rule(message, 0), Rule::Answer(0));
    }
    for message in [WM_MOUSEWHEEL, WM_MOUSEHWHEEL, WM_CONTEXTMENU] {
        assert_eq!(rule(message, 0), Rule::Answer(0));
    }
    for message in [WM_NCLBUTTONDOWN, WM_NCLBUTTONUP] {
        assert_eq!(rule(message, CAPTION), Rule::Answer(0));
        assert_eq!(rule(message, CLOSE), Rule::Windows);
    }
    for message in [WM_NCLBUTTONDBLCLK, WM_NCRBUTTONUP, WM_NCXBUTTONDOWN] {
        assert_eq!(rule(message, CLOSE), Rule::Answer(0));
    }
}

#[test]
fn closing_is_the_only_window_command() {
    assert_eq!(rule(WM_SYSCOMMAND, SC_CLOSE as usize), Rule::Windows);
    // the low four bits are Windows' own
    assert_eq!(rule(WM_SYSCOMMAND, SC_CLOSE as usize | 3), Rule::Windows);
    for command in [SC_MINIMIZE, SC_MAXIMIZE, SC_RESTORE, SC_MOVE, SC_SIZE] {
        assert_eq!(rule(WM_SYSCOMMAND, command as usize), Rule::Answer(0));
    }
    for command in [SC_KEYMENU, SC_MOUSEMENU, SC_TASKLIST] {
        assert_eq!(rule(WM_SYSCOMMAND, command as usize), Rule::Answer(0));
    }
}

#[test]
fn the_rest_is_as_usual_and_no_move_activates() {
    assert_eq!(rule(WM_WINDOWPOSCHANGING, 0), Rule::NoActivate);
    let usual = [WM_CLOSE, WM_DESTROY, WM_PAINT, WM_TIMER, WM_SIZE];
    for message in usual.into_iter().chain([WM_SETFOCUS, WM_MOUSEMOVE]) {
        assert_eq!(rule(message, 0), Rule::Usual, "{message:#x}");
    }
}

#[test]
fn use_is_a_press_a_key_a_command_or_the_focus() {
    let used = [
        WM_SETFOCUS,
        WM_KEYDOWN,
        WM_SYSKEYDOWN,
        WM_LBUTTONDOWN,
        WM_NCLBUTTONDOWN,
        WM_SYSCOMMAND,
    ];
    assert!(used.into_iter().all(is_use));
    let unused = [
        WM_MOUSEMOVE,
        WM_MOUSEWHEEL,
        WM_TIMER,
        WM_PAINT,
        WM_KILLFOCUS,
    ];
    assert!(!unused.into_iter().any(is_use));
}

/// The normal window is exactly what it was. A test run's is never activated by a click but
/// is a normal desktop window the owner can watch: a taskbar button, not a tool window, not
/// kept on top.
#[test]
fn only_a_test_run_has_other_styles() {
    assert_eq!(styles(false), (0, WS_OVERLAPPEDWINDOW));
    let (extended, style) = styles(true);
    assert_ne!(extended & WS_EX_NOACTIVATE, 0);
    assert_ne!(extended & WS_EX_APPWINDOW, 0, "the taskbar button");
    assert_eq!(extended & (WS_EX_TOOLWINDOW | WS_EX_TOPMOST), 0);
    assert_ne!(style & WS_SYSMENU, 0, "the close button");
    assert_eq!(
        style & (WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME | WS_VISIBLE),
        0
    );
}

/// It is first shown visible, on top as any new window, and never activated: not behind all
/// others any more (owner, 2026-12-04), and still without the focus.
#[test]
fn a_test_run_window_is_shown_on_top_without_activation() {
    let (after, flags) = show_place();
    assert_eq!(after, HWND_TOP);
    assert_ne!(after, HWND_BOTTOM);
    assert_ne!(flags & SWP_NOACTIVATE, 0, "never takes the focus");
    assert_ne!(flags & SWP_SHOWWINDOW, 0, "visible");
    assert_eq!(flags & SWP_HIDEWINDOW, 0);
}
