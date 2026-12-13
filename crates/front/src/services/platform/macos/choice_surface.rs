//! Main-thread AppKit layer. Keep its exact bitmap for in-process capture.
use super::{Window, c_char, c_int, c_void, check};
use crate::model::{VideoFrame, host::ChoicePrompt};
use std::ffi::CString;

unsafe extern "C" {
    fn psxrs_choice_prepare(window: *mut c_void) -> c_int;
    fn psxrs_choice_focus(window: *mut c_void) -> c_int;
    fn psxrs_choice_draw(
        window: *mut c_void,
        heading: *const c_char,
        row: *const c_char,
        back: c_int,
        pixels: *mut u8,
        length: usize,
    ) -> c_int;
}

impl Window {
    pub fn prepare_choice(&self) -> bool {
        // SAFETY: on the window thread with a live retained view.
        unsafe { psxrs_choice_prepare(self.0) == 0 }
    }

    pub fn choice_focus(&self) -> i32 {
        // SAFETY: plain getter on the window thread.
        unsafe { psxrs_choice_focus(self.0) }
    }

    pub fn display_choice(&self, prompt: &ChoicePrompt) -> Result<VideoFrame, String> {
        let [row] = prompt.rows.as_slice() else {
            return Err("choice surface requires one row".into());
        };
        let text = |s: &str| CString::new(s).map_err(|e| e.to_string());
        let (title, row) = (text(&prompt.title)?, text(row)?);
        let mut bgra = vec![0; 640 * 200 * 4];
        // SAFETY: strings and writable pixel slice live across this synchronous call.
        let code = unsafe {
            psxrs_choice_draw(
                self.0,
                title.as_ptr(),
                row.as_ptr(),
                prompt.can_cancel.into(),
                bgra.as_mut_ptr(),
                bgra.len(),
            )
        };
        check(code, "show choice")?;
        Ok(VideoFrame {
            width: 640,
            height: 200,
            bgra,
        })
    }

    pub fn hide_choice(&self) -> Result<(), String> {
        use std::ptr::{null, null_mut};
        // SAFETY: null heading asks the adapter to hide; it accesses no other buffers.
        let code = unsafe { psxrs_choice_draw(self.0, null(), null(), 0, null_mut(), 0) };
        check(code, "hide choice")
    }
}
