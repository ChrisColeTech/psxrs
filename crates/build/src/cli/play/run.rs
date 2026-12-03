//! The run inside a player's window: the lift run (`cli::lift_run`) on a thread of this process,
//! past the startup boundary, showing the game's frames inside the window. Its stop is written
//! to lift-run.log and becomes the sentence the window shows: running, or where it stopped.
//! The system libraries and the GPU run here, in the window's own process, so the swapchain
//! belongs to the process that owns the window; the lifted guest is a child process that ends
//! with this one (the job the player confines its children in).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use front::model::{Frames, FrontHost, Key, Shows, VideoFrame};

use super::panel::StopPanel;
use super::stop_text::{details, fill, stop_text};
use crate::cli::lift_run::{self, families::Devices, graphics, graphics::Graphics};
use crate::cli::pad_route::PadRoute;
use crate::cli::test_run::silent_line;
use crate::constants::play;

pub struct RunHost {
    state: Arc<Mutex<String>>,
    root: PathBuf,
    log: PathBuf,
    /// The run's GPU, once the window exists.
    graphics: Option<Arc<Graphics>>,
    /// The run's thread: it has finished when the run stopped, however it stopped.
    thread: Option<std::thread::JoinHandle<()>>,
    /// The window's input onto the pad the game reads.
    route: PadRoute,
    silent_audio: bool,
    test: Option<Arc<front::TestRun>>,
    /// What lift-run.log begins with; the run's end is written after it.
    opening: String,
    /// Shows why the run stopped, over its last frame.
    panel: StopPanel,
    closing: super::closing::Closing,
}

impl RunHost {
    /// The host of a run that starts when the window exists (`window_ready`).
    /// Its lift-run.log goes in `logs`, or in a test run's own folder. A silent run's log says
    /// so from the start.
    pub fn start(
        root: &Path,
        logs: &Path,
        silent_audio: bool,
        test: Option<Arc<front::TestRun>>,
    ) -> Result<RunHost, String> {
        let logs = test.as_ref().map_or(logs, |test| test.folder());
        let log = logs.join(play::RUN_LOG);
        let mut opening = String::new();
        if silent_audio {
            opening = format!("{}\n", silent_line(test.is_some()));
            std::fs::write(&log, &opening)
                .map_err(|error| format!("{}: {error}", log.display()))?;
        }
        Ok(RunHost {
            silent_audio,
            test,
            opening,
            state: Arc::new(Mutex::new(play::RUNNING.to_owned())),
            root: root.to_path_buf(),
            log,
            graphics: None,
            thread: None,
            route: PadRoute::default(),
            panel: StopPanel::default(),
            closing: super::closing::Closing::default(),
        })
    }

    /// Starts the run, which shows its frames inside `window`; its end becomes the window's
    /// sentence and lift-run.log's last line.
    fn launch(&mut self, window: isize) {
        let (state, root, log) = (Arc::clone(&self.state), self.root.clone(), self.log.clone());
        let graphics = graphics::create(Some(window));
        self.graphics = Some(Arc::clone(&graphics));
        let devices = Devices {
            graphics,
            pad: self.route.pad(),
            silent_audio: self.silent_audio,
            test: self.test.clone(),
        };
        let opening = self.opening.clone();
        let started = std::thread::Builder::new()
            .name("lift-run".to_owned())
            .spawn(move || {
                let result = lift_run::execute(&root, true, &devices);
                let line = match &result {
                    Ok(()) => String::new(),
                    Err(error) => format!("{}{error}\n", play::ERROR_PREFIX),
                };
                if let Err(error) = std::fs::write(&log, opening + &line) {
                    eprintln!("{}: {error}", log.display());
                }
                set(&state, stop_text(result.is_ok(), &line, &details(&log)));
            });
        match started {
            Ok(thread) => self.thread = Some(thread),
            Err(error) => set(&self.state, fill(play::NOT_STARTED, &error.to_string())),
        }
    }
}

fn set(state: &Mutex<String>, text: String) {
    if let Ok(mut slot) = state.lock() {
        *slot = text;
    }
}

impl FrontHost for RunHost {
    fn focus_changed(&mut self, _focused: bool) {}

    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, button: input::Button, pressed: bool) {
        self.route.button(button, pressed);
    }

    fn touch_changed(&mut self, x: u32, y: u32, pressed: bool) {
        self.route.touch(x, y, pressed);
    }

    fn quit_requested(&mut self) {
        self.panel.close();
    }

    fn close_ready(&mut self) -> Result<bool, String> {
        if !self.panel.stopped() {
            return Ok(false);
        }
        self.closing.begin(self.graphics.clone());
        self.closing.ready()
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
        // The thread writes why it ended before it ends, unless it panicked.
        if ended && *state == play::RUNNING {
            *state = format!("{} {}", play::THREAD_ENDED, details(&self.log));
        }
        Some(state.clone())
    }
}
