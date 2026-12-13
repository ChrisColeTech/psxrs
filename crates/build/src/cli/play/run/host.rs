use super::{RunHost, details, play};
use front::model::{Frames, FrontHost, Key, Shows, VideoFrame};

impl FrontHost for RunHost {
    fn enable_choices(&mut self) -> bool {
        self.enable_save()
    }

    fn choice_prompt(&self) -> Option<front::model::host::ChoicePrompt> {
        self.prompt()
    }

    fn answer_choice(&mut self, generation: u64, row: Option<usize>) -> bool {
        self.route.pad().answer_save_choice(generation, row)
    }

    fn focus_changed(&mut self, _focused: bool) {}
    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, button: input::Button, pressed: bool) {
        self.route.button(button, pressed);
    }

    fn motion_changed(&mut self, _device: &str, motion: input::Motion) {
        self.route.motion(motion);
    }

    fn touch_changed(&mut self, x: u32, y: u32, pressed: bool) {
        self.route.touch(x, y, pressed);
    }

    fn quit_requested(&mut self) {
        self.route.pad().close_save_choices();
        if let Some(graphics) = &self.graphics {
            graphics.cancel_host_wait();
        }
        self.panel.close();
    }

    fn close_waiting_on(&self) -> &'static str {
        self.closing.waiting_on()
    }

    fn close_ready(&mut self) -> Result<bool, String> {
        if !self.panel.stopped() {
            return Ok(false);
        }
        self.closing.begin(self.graphics.clone());
        // Both front loops keep pumping and enforce the close deadline. Detach
        // releases blocked imports; the runtime must also finish its final log.
        if !self.closing.ready()? || self.thread.as_ref().is_some_and(|run| !run.is_finished()) {
            return Ok(false);
        }
        if let Some(run) = self.thread.take()
            && run.join().is_err()
        {
            // Runtime failure, not a failed detach (which would abort the front).
            eprintln!("{}{}", play::ERROR_PREFIX, play::THREAD_ENDED);
        }
        Ok(true)
    }

    fn set_fps_limit(&mut self, fps: u32) -> Result<(), String> {
        let graphics = self.graphics.as_ref().ok_or(play::HOST_NOT_READY)?;
        graphics.set_fps_limit(fps);
        Ok(())
    }

    fn gpu_available(&self) -> bool {
        self.graphics
            .as_ref()
            .is_some_and(|graphics| graphics.available())
    }

    fn diagnostics(&mut self) -> String {
        let state = self.run_state().unwrap_or_default();
        let running = self.frames().running;
        let graphics = self
            .graphics
            .as_ref()
            .map(|graphics| graphics.diagnostics())
            .unwrap_or_default();
        let imports = crate::cli::lift_run::diagnostics::snapshot();
        let identity = crate::cli::identity::text().unwrap_or_default();
        format!(
            "{identity}\nruntime_thread_running {running}\nruntime_state {state}\n\
                 runtime_log {}\n{graphics}{imports}",
            self.log.display()
        )
    }

    fn axes_changed(&mut self, _device: &str, axes: input::Axes) {
        self.route.axes(axes);
    }

    fn pad_output(&mut self) -> Option<input::Output> {
        Some(self.route.output())
    }

    fn window_ready(&mut self, handle: isize) {
        self.launch(handle);
    }

    fn video_frame(&mut self) -> Option<VideoFrame> {
        let (width, height, bgra) = self.graphics.as_ref()?.last_frame()?;
        Some(VideoFrame {
            width,
            height,
            bgra,
        })
    }

    fn frames(&mut self) -> Frames {
        Frames {
            shown: self.graphics.as_ref().map_or(0, |run| run.frames_shown()),
            running: self.thread.as_ref().is_some_and(|run| !run.is_finished()),
        }
    }

    fn window_shows(&mut self) -> Shows {
        let covered = self
            .graphics
            .as_ref()
            .is_some_and(|run| run.covers_window());
        match (covered, self.frames().running) {
            (false, _) => Shows::Painted,
            (true, true) => Shows::Frames,
            (true, false) => self.panel.shows(),
        }
    }

    fn show_panel(&mut self, panel: VideoFrame) {
        if let Some(graphics) = self.graphics.clone() {
            self.panel.show(panel, move |panel| {
                graphics.show_panel(panel.width, panel.height, &panel.bgra)
            });
        }
    }

    fn run_state(&mut self) -> Option<String> {
        let ended = self.thread.as_ref().is_some_and(|run| run.is_finished());
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        if ended && *state == play::RUNNING {
            *state = format!("{} {}", play::THREAD_ENDED, details(&self.log));
        }
        Some(state.clone())
    }
}
