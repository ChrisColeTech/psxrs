//! The popup never borrows the parent's message-loop State, even on synchronous repaint.
use super::card::Layout;
use crate::model::{VideoFrame, host::ChoicePrompt};
use std::cell::{Cell, RefCell};
use std::{ptr, rc::Rc};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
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
    owner: HWND,
    position: Option<(i32, i32, Layout, u64, usize)>,
    pub client: (u32, u32),
}

impl Popup {
    pub fn create(owner: HWND) -> Option<Self> {
        let paint = Rc::new(Paint::default());
        // SAFETY: owner is live. Attach the paint state only
        // after creation, with a dedicated strong reference until WM_NCDESTROY.
        unsafe {
            let mut rect = RECT::default();
            if GetClientRect(owner, &mut rect) == 0
                || !Layout::ready(rect.right, rect.bottom, GetDpiForWindow(owner))
            {
                return None;
            }
            let hwnd = super::window_class::create(owner)?;
            let data = Rc::into_raw(paint.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != data as isize {
                Rc::decrement_strong_count(data);
                DestroyWindow(hwnd);
                return None;
            }
            Some(Self {
                hwnd,
                owner,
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

    pub fn ready(&self) -> bool {
        // SAFETY: these queries do not dispatch input or dereference the stored pointer.
        unsafe {
            !self.paint.closed.get()
                && self.paint.painted.get()
                && self.position.is_some()
                && IsWindowVisible(self.hwnd) != 0
                && IsWindowVisible(self.owner) != 0
                && IsIconic(self.owner) == 0
                && GetWindow(self.hwnd, GW_OWNER) == self.owner
                && GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) == Rc::as_ptr(&self.paint) as isize
        }
    }

    pub fn image(&self) -> Option<std::cell::Ref<'_, VideoFrame>> {
        if !self.ready() {
            return None;
        }
        std::cell::Ref::filter_map(self.paint.image.borrow(), Option::as_ref).ok()
    }

    pub fn display(&mut self, owner: HWND, prompt: &ChoicePrompt, row: usize) -> Option<bool> {
        if self.paint.closed.get() || owner != self.owner {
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
            let position = Some((x, y, layout, prompt.generation, row));
            if self.position != position {
                self.paint.painted.set(false);
                self.paint.image.replace(Some(layout.draw(prompt, row)?));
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
                self.position = position;
                InvalidateRect(self.hwnd, ptr::null(), 0);
                UpdateWindow(self.hwnd);
            }
            self.ready().then_some(true)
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

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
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
                WM_PRINT | WM_PRINTCLIENT => {
                    let printed = blit(paint, w as HDC);
                    #[cfg(test)]
                    eprintln!("popup={hwnd:p} print message={msg:#x} blit={printed}");
                    return printed as isize;
                }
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

#[cfg(test)]
#[path = "../tests/choice_popup.rs"]
mod tests;
