/// Owned text for one visible, nonmodal choice. A generation is valid for one answer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChoicePrompt {
    pub generation: u64,
    pub title: String,
    pub rows: Vec<String>,
    pub can_cancel: bool,
}

/// The window talks to its owner only through this trait, so the front never names a console.
/// P1's `show` verb implements it to hold the window open; the runtime's control path implements it
/// later. Called from the message loop, on the window's thread.
pub trait FrontHost {
    /// Call before window_ready only when a visible choice surface is available.
    fn enable_choices(&mut self) -> bool {
        false
    }

    /// None means no active choice. Never wait for guest progress on the UI thread.
    fn choice_prompt(&self) -> Option<ChoicePrompt> {
        None
    }

    /// Answer a displayed generation with a fresh input edge. None means Back.
    /// Acceptance withdraws the prompt; stale, duplicate and invalid choices fail.
    fn answer_choice(&mut self, _generation: u64, _row: Option<usize>) -> bool {
        false
    }

    /// Changes only the host-added presentation wait, never the guest clock or vblank.
    fn set_fps_limit(&mut self, _fps: u32) -> Result<(), String> {
        Err(crate::constants::actions::CAP_UNAVAILABLE.to_owned())
    }

    /// Real backend snapshot, with missing capabilities described rather than fabricated.
    fn diagnostics(&mut self) -> String {
        String::new()
    }

    fn gpu_available(&self) -> bool {
        false
    }
    /// The window gained or lost the foreground.
    fn focus_changed(&mut self, focused: bool);

    /// A key or button went down while the window had focus.
    fn key_down(&mut self, key: Key);

    /// A keyboard, real pad or control-pipe button changed state.
    fn button_changed(&mut self, device: &str, button: input::Button, pressed: bool);

    /// A real pad's motion sensors gave a reading.
    fn motion_changed(&mut self, _device: &str, _motion: input::Motion) {}

    /// The control pipe changed the shell touch state in 1280x720 coordinates.
    fn touch_changed(&mut self, x: u32, y: u32, pressed: bool);

    /// The user asked to close the window: the X, Escape, or the console's close.
    fn quit_requested(&mut self);

    /// Poll after quit_requested while the message loop keeps HWND alive. True only after
    /// all presentation users have drained/detached. Never block the window thread on WSI.
    fn close_ready(&mut self) -> Result<bool, String> {
        Ok(true)
    }

    /// Last incomplete close stage, for the window's bounded shutdown report.
    fn close_waiting_on(&self) -> &'static str {
        "presentation detach"
    }

    /// The window exists: `handle` is its native handle, for a run that shows its frames inside
    /// it. Called once, before the first message is dispatched.
    fn window_ready(&mut self, _handle: isize) {}

    /// The frame the run last presented in the window, when it shows video there; a capture
    /// then saves this frame instead of asking the system for the window's picture.
    fn video_frame(&mut self) -> Option<VideoFrame> {
        None
    }

    /// The frames the run has shown in the window, and whether it is still going, for the rate
    /// in the title. Asked every timer tick, so it must not wait for anything.
    fn frames(&mut self) -> super::Frames {
        super::Frames::default()
    }

    /// What the run behind the window is doing now, in a sentence (running, or where it stopped):
    /// painted under the details and written to run.log each time it changes. None: no run.
    fn run_state(&mut self) -> Option<String> {
        None
    }

    /// What the window shows now. Asked every timer tick, so it must not wait for anything.
    fn window_shows(&mut self) -> super::Shows {
        super::Shows::default()
    }

    /// The panel as it was just painted, at the window's size, to be shown in place of the last
    /// frame. Called on each paint while `window_shows` takes it; it must not wait for the device.
    fn show_panel(&mut self, _panel: VideoFrame) {}

    /// A real pad's sticks or triggers moved, or the control pipe holds or lets go of some (its
    /// values replace a real pad's until then).
    fn axes_changed(&mut self, _device: &str, _axes: input::Axes) {}

    /// The motors and light bar the run wants on the player's pads now. None: nothing asked.
    fn pad_output(&mut self) -> Option<input::Output> {
        None
    }
}

/// A presented frame: `width` x `height` texels, four bytes each in B, G, R, A order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Keys the front reports in P1. Grown by the input slice (Cross, Circle, Options, touchpad arrive
/// with the pad layer); the names are the host's, and the mapping to console buttons lives above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    F1,
    F3,
    F11,
    AltEnter,
    Close,
}
