//! The popup never borrows the parent's message-loop State, even on synchronous repaint.
use super::card::Layout;
use crate::constants::choice as words;
use crate::model::{VideoFrame, host::ChoicePrompt};
use std::cell::{Cell, RefCell};
use std::{ptr, rc::Rc};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
struct Paint {
    image: RefCell<Option<VideoFrame>>,
    painted: Cell<bool>,
    closed: Cell<bool>,
}

pub(super) struct Popup {
    hwnd: HWND,
    paint: Rc<Paint>,
    position: Option<(i32, i32, Layout)>,
    pub client: (u32, u32),
}

impl Popup {
    pub fn create(owner: HWND) -> Option<Self> {
        let paint = Rc::new(Paint::default());
        let name: Vec<_> = words::CLASS.encode_utf16().chain([0]).collect();
        // SAFETY: owner is live, name lives through creation. Attach the paint state only
        // after creation, with a dedicated strong reference until WM_NCDESTROY.
        unsafe {
            let mut rect = RECT::default();
            if GetClientRect(owner, &mut rect) == 0
                || !Layout::ready(rect.right, rect.bottom, GetDpiForWindow(owner))
            {
                return None;
            }
            let instance = GetModuleHandleW(ptr::null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&class) == 0 {
                return None;
            }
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
            if hwnd.is_null() {
                return None;
            }
            let data = Rc::into_raw(paint.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != data as isize {
                Rc::decrement_strong_count(data);
                DestroyWindow(hwnd);
                return None;
            }
            Some(Self {
                hwnd,
                paint,
                position: None,
                client: (0, 0),
            })
        }
    }

    pub fn hide(&mut self) {
        if self.position.take().is_some() && !self.paint.closed.get() {
            // SAFETY: owned UI-thread popup, not the game window.
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
        self.paint.painted.set(false);
    }

    pub fn image(&self) -> Option<std::cell::Ref<'_, VideoFrame>> {
        if self.paint.closed.get() || !self.paint.painted.get() {
            return None;
        }
        std::cell::Ref::filter_map(self.paint.image.borrow(), Option::as_ref).ok()
    }

    pub fn display(&mut self, owner: HWND, prompt: &ChoicePrompt, row: usize) -> Option<bool> {
        if self.paint.closed.get() {
            return None;
        }
        // SAFETY: both handles belong to this UI thread; queries write only local structs.
        unsafe {
            let mut client = RECT::default();
            let mut origin = POINT::default();
            if GetClientRect(owner, &mut client) == 0 || ClientToScreen(owner, &mut origin) == 0 {
                return None;
            }
            let (w, h) = (client.right, client.bottom);
            let dpi = GetDpiForWindow(owner);
            if IsIconic(owner) != 0
                || IsWindowVisible(owner) == 0
                || Layout::fit(w, h, dpi, 1).is_none()
            {
                self.hide();
                return Some(false);
            }
            let layout = Layout::fit(w, h, dpi, prompt.rows.len())?;
            let x = origin.x + (w - layout.width) / 2;
            let y = origin.y + (h - layout.height) / 2;
            self.client = (w as u32, h as u32);
            if self.position != Some((x, y, layout)) {
                self.paint.image.replace(Some(layout.draw(prompt, row)?));
                self.paint.painted.set(false);
                let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER | SWP_NOZORDER;
                if SetWindowPos(
                    self.hwnd,
                    HWND_TOP,
                    x,
                    y,
                    layout.width,
                    layout.height,
                    flags,
                ) == 0
                {
                    return None;
                }
                self.position = Some((x, y, layout));
                InvalidateRect(self.hwnd, ptr::null(), 0);
                UpdateWindow(self.hwnd);
            }
            (self.paint.painted.get() && IsWindowVisible(self.hwnd) != 0).then_some(true)
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        if !self.hwnd.is_null() && !self.paint.closed.get() {
            // SAFETY: the owner thread destroys its window once, unless owner teardown did so.
            unsafe { DestroyWindow(self.hwnd) };
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: creation supplies a live Rc allocation; window ownership ends in WM_NCDESTROY.
    unsafe {
        let data = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Paint;
        if let Some(paint) = data.as_ref() {
            match msg {
                WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
                WM_CLOSE => return 0,
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &mut ps);
                    paint.painted.set(blit(paint, dc));
                    EndPaint(hwnd, &ps);
                    return 0;
                }
                WM_PRINT | WM_PRINTCLIENT => return blit(paint, w as HDC) as isize,
                WM_NCDESTROY => {
                    paint.closed.set(true);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    Rc::decrement_strong_count(data);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

fn blit(paint: &Paint, dc: HDC) -> bool {
    paint
        .image
        .borrow()
        .as_ref()
        .is_some_and(|frame| super::card::blit(frame, dc))
}
