//! The AppKit window adapter's C ABI (docs/13 §4.5): opaque handles, C types, one error code
//! per entry, consumed here as safe methods; `unsafe` stays here, in `services/platform`.

use std::ffi::{c_char, c_int, c_void};

/// The adapter's error codes (`psxrs_front.h`); 0 is success.
const OK: c_int = 0;
const ERR_APP: c_int = 1;
const ERR_WINDOW: c_int = 2;
const ERR_ARGUMENT: c_int = 3;

pub const EVENT_KEY_DOWN: c_int = 1;
pub const EVENT_KEY_UP: c_int = 2;
pub const EVENT_CLOSE: c_int = 4;
pub const EVENT_RESIZE: c_int = 5;

/// One drained event: its kind, a key code and modifiers for key events, and the new size.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Event {
    pub kind: c_int,
    pub key_code: u16,
    pub modifiers: u32,
    pub width: f64,
    pub height: f64,
}

/// The shared NSApplication, and one window, as opaque adapter handles.
pub struct App(*mut c_void);
pub struct Window(*mut c_void);

// SAFETY: single pointers owned by the adapter, driven from the one window thread (docs/13 §4.4).
unsafe impl Send for App {}
// SAFETY: as `App`: a single pointer owned by the adapter, driven from one thread.
unsafe impl Send for Window {}
unsafe extern "C" {
    fn psxrs_app_init(out: *mut *mut c_void) -> c_int;
    fn psxrs_window_create(
        app: *mut c_void,
        title: *const c_char,
        width: f64,
        height: f64,
        out: *mut *mut c_void,
    ) -> c_int;
    fn psxrs_window_layer(window: *mut c_void) -> *mut c_void;
    fn psxrs_window_set_title(window: *mut c_void, text: *const c_char, len: usize) -> c_int;
    fn psxrs_window_set_details(window: *mut c_void, text: *const c_char, len: usize) -> c_int;
    fn psxrs_window_set_run_state(window: *mut c_void, text: *const c_char, len: usize) -> c_int;
    fn psxrs_window_set_icon(
        window: *mut c_void,
        bgra: *const u8,
        width: u32,
        height: u32,
    ) -> c_int;
    fn psxrs_window_show(window: *mut c_void) -> c_int;
    fn psxrs_window_scale(window: *mut c_void) -> f64;
    fn psxrs_layer_set_size(window: *mut c_void, width: f64, height: f64);
    fn psxrs_window_toggle_fullscreen(window: *mut c_void) -> c_int;
    fn psxrs_window_close(window: *mut c_void);
    fn psxrs_next_event(window: *mut c_void, wait_ms: f64, out: *mut Event) -> c_int;
    fn psxrs_app_release(app: *mut c_void);
    fn psxrs_window_release(window: *mut c_void);
}

fn message(code: c_int) -> &'static str {
    match code {
        ERR_APP => "the shared NSApplication could not be created or activated",
        ERR_WINDOW => "the NSWindow or its content view could not be created",
        ERR_ARGUMENT => "an argument was invalid",
        _ => "an unknown adapter error",
    }
}

fn check(code: c_int, what: &str) -> Result<(), String> {
    if code == OK {
        Ok(())
    } else {
        Err(format!(
            "AppKit window: could not {what}: {}",
            message(code)
        ))
    }
}

impl App {
    pub fn init() -> Result<Self, String> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: raw points to writable storage the adapter fills with the shared app.
        let code = unsafe { psxrs_app_init(&mut raw) };
        check(code, "start the AppKit application")?;
        Ok(Self(raw))
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // SAFETY: the adapter owns the shared NSApplication; releasing it is a no-op there.
        unsafe { psxrs_app_release(self.0) };
    }
}

impl Window {
    pub fn create(app: &App, title: &str, width: f64, height: f64) -> Result<Self, String> {
        let title = std::ffi::CString::new(title).map_err(|error| error.to_string())?;
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: title is a live NUL-terminated string for the call's duration; raw is filled.
        let code = unsafe { psxrs_window_create(app.0, title.as_ptr(), width, height, &mut raw) };
        check(code, "create the AppKit window")?;
        Ok(Self(raw))
    }

    /// The content view's `CAMetalLayer*`, handed to `gpu` as an `isize` (`VK_EXT_metal_surface`).
    pub fn layer(&self) -> isize {
        // SAFETY: a plain getter of the view's retained layer pointer.
        unsafe { psxrs_window_layer(self.0) as isize }
    }

    pub fn show(&self) -> Result<(), String> {
        // SAFETY: a plain method call on this window's retained handle.
        let code = unsafe { psxrs_window_show(self.0) };
        check(code, "show the AppKit window")
    }

    pub fn set_title(&self, text: &str) -> Result<(), String> {
        send_text(self.0, text, psxrs_window_set_title)
    }

    pub fn set_details(&self, text: &str) -> Result<(), String> {
        send_text(self.0, text, psxrs_window_set_details)
    }

    pub fn set_run_state(&self, text: &str) -> Result<(), String> {
        send_text(self.0, text, psxrs_window_set_run_state)
    }

    pub fn set_icon(&self, bgra: &[u8], width: u32, height: u32) -> Result<(), String> {
        // SAFETY: bgra is live for the call and of width x height x 4 bytes.
        let code = unsafe { psxrs_window_set_icon(self.0, bgra.as_ptr(), width, height) };
        check(code, "set the window icon")
    }

    pub fn scale(&self) -> f64 {
        // SAFETY: a plain getter.
        unsafe { psxrs_window_scale(self.0) }
    }

    /// The CAMetalLayer drawable size in pixels (points times the backing scale).
    pub fn set_layer_size(&self, width: f64, height: f64) {
        // SAFETY: a plain setter of the retained layer.
        unsafe { psxrs_layer_set_size(self.0, width, height) };
    }

    pub fn toggle_fullscreen(&self) -> Result<(), String> {
        // SAFETY: a plain method call on this window's retained handle.
        let code = unsafe { psxrs_window_toggle_fullscreen(self.0) };
        check(code, "toggle fullscreen")
    }

    pub fn close(&self) {
        // SAFETY: the adapter owns the window and closes it once the host is ready.
        unsafe { psxrs_window_close(self.0) };
    }

    /// Drains one app event, waiting at most `wait_ms` milliseconds for one.
    pub fn next_event(&self, wait_ms: f64) -> Result<Event, String> {
        let mut event = Event::default();
        // SAFETY: event points to writable storage the adapter initializes.
        let code = unsafe { psxrs_next_event(self.0, wait_ms, &mut event) };
        check(code, "drain the AppKit event")?;
        Ok(event)
    }
}
/// Sends a UTF-8 string to an adapter entry that takes a pointer and a length.
fn send_text(
    window: *mut c_void,
    text: &str,
    set: unsafe extern "C" fn(*mut c_void, *const c_char, usize) -> c_int,
) -> Result<(), String> {
    let bytes = text.as_bytes();
    // SAFETY: `set` reads `bytes`/its length in full; both live for the call.
    match unsafe { set(window, bytes.as_ptr().cast(), bytes.len()) } {
        0 => Ok(()),
        code => Err(format!(
            "AppKit window: could not set text: {}",
            message(code)
        )),
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the adapter owns the window and clears its delegate/content view on release.
        unsafe { psxrs_window_release(self.0) };
    }
}

#[cfg(test)]
#[path = "../tests/awake.rs"]
mod tests;
