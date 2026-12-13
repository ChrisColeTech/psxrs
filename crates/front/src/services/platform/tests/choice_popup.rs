use super::*;
use crate::services::platform::{canvas, capture, choice, fullscreen::tests::with_state, presses};
use windows_sys::Win32::Storage::Xps::{PW_CLIENTONLY, PrintWindow};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus};

struct Owner(HWND);

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: only this thread owns the fixture window.
        unsafe { DestroyWindow(self.0) };
    }
}

fn check(hwnd: HWND) {
    // SAFETY: queries only; never activate or send input to the desktop.
    unsafe {
        let mut pid = 0;
        assert_ne!(GetWindowThreadProcessId(hwnd, &mut pid), 0);
        assert_eq!(pid, std::process::id());
        assert_ne!(IsWindowVisible(hwnd), 0);
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        assert_ne!(style & WS_EX_NOACTIVATE, 0);
        assert_eq!(style & WS_EX_TOPMOST, 0);
        assert_ne!(GetForegroundWindow(), hwnd);
        assert_ne!(GetActiveWindow(), hwnd);
        assert_ne!(GetFocus(), hwnd);
    }
}

fn picture(popup: &mut Popup, prompt: &ChoicePrompt, row: usize) -> Vec<u8> {
    let owner = popup.owner;
    assert_eq!(popup.display(owner, prompt, row), Some(true));
    check(owner);
    check(popup.hwnd);
    // SAFETY: both HWNDs were checked against this process.
    unsafe { assert_eq!(GetWindow(popup.hwnd, GW_OWNER), owner) };
    let mut rect = RECT::default();
    // SAFETY: live PID-checked popup and local writable client rectangle.
    unsafe { assert_ne!(GetClientRect(popup.hwnd, &mut rect), 0) };
    // Request client painting without the shell's full-content compositor flag.
    let mut printed = false;
    let actual = canvas::draw(rect.right, rect.bottom, |dc| {
        // SAFETY: synchronous print into an independent memory DC for this popup.
        printed = unsafe { PrintWindow(popup.hwnd, dc, PW_CLIENTONLY) != 0 };
    })
    .unwrap();
    assert!(printed);
    let expected = popup.image().unwrap();
    assert_eq!(
        (actual.width, actual.height),
        (expected.width, expected.height)
    );
    let pixels = actual.bgra.as_chunks::<4>().0;
    // PrintWindow does not guarantee the reserved alpha byte.
    let mismatches = pixels
        .iter()
        .zip(expected.bgra.as_chunks::<4>().0)
        .filter(|(a, b)| a[..3] != b[..3])
        .count();
    eprintln!(
        "owner={owner:p} popup={:p} generation={} row={row} {}x{} first={:?} mismatches={mismatches}",
        popup.hwnd, prompt.generation, actual.width, actual.height, pixels[0]
    );
    assert!(pixels.iter().any(|p| p[..3] != pixels[0][..3]));
    assert_eq!(mismatches, 0);
    actual.bgra
}

fn cycle(owner: HWND, first: bool) {
    let mut popup = Popup::create(owner).unwrap();
    let hwnd = popup.hwnd;
    let mut prompt = ChoicePrompt {
        generation: 1,
        title: "Window fixture".into(),
        rows: vec!["First".into(), "Second".into()],
        can_cancel: true,
    };
    let original = picture(&mut popup, &prompt, 0);
    let moved = picture(&mut popup, &prompt, 1);
    assert!(original != moved);
    prompt.generation += 1;
    prompt.title = "Updated fixture".into();
    assert!(moved != picture(&mut popup, &prompt, 1));
    popup.paint.image.take();
    // SAFETY: force a genuine repaint without backing pixels on this owned popup.
    unsafe {
        assert_ne!(InvalidateRect(hwnd, ptr::null(), 0), 0);
        UpdateWindow(hwnd);
    }
    assert!(!popup.ready());
    popup.hide();
    assert!(popup.image().is_none());
    // SAFETY: this test owns the popup on this thread.
    unsafe { assert_eq!(IsWindowVisible(hwnd), 0) };
    picture(&mut popup, &prompt, 1);
    let paint = popup.paint.clone();
    with_state("choice-live", |state, seen| {
        seen.borrow_mut().prompt = Some(prompt.clone());
        state.choice.enabled = true;
        state.choice.popup = Some(popup);
        choice::display(owner, state);
        choice::settled(state);
        assert!(state.choice.armed);
        // SAFETY: simulate a visibility loss or unexpected teardown on our own HWND only.
        unsafe {
            if first {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                assert_ne!(DestroyWindow(hwnd), 0);
            }
        }
        presses::key(state, 0x58, true, true);
        assert!(seen.borrow().answers.is_empty());
        assert_eq!(seen.borrow().quits, 1);
    });
    assert!(paint.closed.get());
    assert_eq!(Rc::strong_count(&paint), 1);
    // SAFETY: query only, after the window's owning wrapper dropped.
    unsafe { assert_eq!(IsWindow(hwnd), 0) };
}

#[test]
fn choice_popup_window() {
    if std::env::var("PSXRS_CHOICE_WINDOW_TEST").as_deref() != Ok("1") {
        return;
    }
    eprintln!("choice fixture PID={}", std::process::id());
    let class: Vec<_> = "STATIC\0".encode_utf16().collect();
    let title: Vec<_> = "Choice fixture owner\0".encode_utf16().collect();
    // SAFETY: private fixture thread, terminated strings and no activation or focus APIs.
    unsafe {
        let dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        assert!(!dpi.is_null());
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            10,
            10,
            960,
            640,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null(),
        );
        assert!(!hwnd.is_null());
        let owner = Owner(hwnd);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
        check(hwnd);
        eprintln!("owner DPI={}", GetDpiForWindow(hwnd));
        let frame = capture::grab(hwnd).unwrap();
        assert_eq!((frame.width, frame.height), (960, 640));
        // The host can decline immediately after the hidden popup is created.
        let declined = Popup::create(hwnd).unwrap();
        let hidden = declined.hwnd;
        assert_eq!(IsWindowVisible(hidden), 0);
        drop(declined);
        assert_eq!(IsWindow(hidden), 0);
        cycle(hwnd, true);
        cycle(hwnd, false);
        check(hwnd);
        drop(owner);
        assert_eq!(IsWindow(hwnd), 0);
        SetThreadDpiAwarenessContext(dpi);
        eprintln!("choice fixture teardown complete");
    }
}
