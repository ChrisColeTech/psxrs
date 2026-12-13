//! The process keeps its local class after the last popup (including an opt-out) closes.
use std::ptr;
use windows_sys::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(super) fn create(owner: HWND) -> Option<HWND> {
    let name: Vec<_> = crate::constants::choice::CLASS
        .encode_utf16()
        .chain([0])
        .collect();
    let instance = register(&name, Some(super::popup::procedure))?;
    // SAFETY: name lives through creation and the caller owns the live parent window.
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            name.as_ptr(),
            ptr::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            owner,
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        (!hwnd.is_null()).then_some(hwnd)
    }
}

fn register(name: &[u16], procedure: WNDPROC) -> Option<HINSTANCE> {
    if name.last() != Some(&0) {
        return None;
    }
    // SAFETY: the terminated class name lives through both calls; actual is writable.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        if instance.is_null() {
            return None;
        }
        let class = WNDCLASSW {
            lpfnWndProc: procedure,
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&class) != 0 {
            return Some(instance);
        }
        let mut actual = WNDCLASSW::default();
        (GetLastError() == ERROR_CLASS_ALREADY_EXISTS
            && GetClassInfoW(instance, name.as_ptr(), &mut actual) != 0
            && matches_class(&class, &actual))
        .then_some(instance)
    }
}

fn matches_class(expected: &WNDCLASSW, actual: &WNDCLASSW) -> bool {
    expected.hInstance == actual.hInstance
        && expected.style == actual.style
        && expected.cbClsExtra == actual.cbClsExtra
        && expected.cbWndExtra == actual.cbWndExtra
        && matches!((expected.lpfnWndProc, actual.lpfnWndProc),
            (Some(a), Some(b)) if std::ptr::fn_addr_eq(a, b))
}

#[test]
fn reject_another_module_or_procedure_even_with_the_same_name() {
    let expected = WNDCLASSW {
        lpfnWndProc: Some(super::popup::procedure),
        ..Default::default()
    };
    let mut actual = expected;
    assert!(matches_class(&expected, &actual));
    actual.hInstance = ptr::dangling_mut();
    assert!(!matches_class(&expected, &actual));
    actual.hInstance = expected.hInstance;
    actual.lpfnWndProc = Some(DefWindowProcW);
    assert!(!matches_class(&expected, &actual));
}
