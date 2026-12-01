use windows_sys::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP, WM_SYSKEYUP};

use super::{VK_F4, WM_SYSKEYDOWN, is_alt_f4};

/// Alt+F4 goes to Windows. Every other key stays with the window: the shell's own (Escape, F1,
/// F3, F11, Alt+Enter), the game's, and Alt and F10, which would open the window menu.
#[test]
fn alt_f4_is_the_only_key_passed_on() {
    for key in 0..=255usize {
        let expected = key == usize::from(VK_F4);
        assert_eq!(is_alt_f4(WM_SYSKEYDOWN, key), expected, "{key:#x}");
        for message in [WM_KEYDOWN, WM_KEYUP, WM_SYSKEYUP] {
            assert!(!is_alt_f4(message, key), "{message:#x} {key:#x}");
        }
    }
}
