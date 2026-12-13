//! The run inside a player's window: the lift run (`cli::lift_run`) on a thread of this process,
//! past the startup boundary, showing the game's frames inside the window. Its stop is written
//! to lift-run.log and becomes the sentence the window shows: running, or where it stopped.
//! The system libraries and the GPU run here, in the window's own process, so the swapchain
//! belongs to the process that owns the window; the lifted guest is a child process that ends
//! with this one (the job the player confines its children in).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod choice;
mod host;
#[cfg(test)]
#[path = "tests/run_close.rs"]
mod tests;

use super::panel::StopPanel;
use super::stop_text::{details, fill, stop_text};
use crate::cli::lift_run::{self, families::Devices, graphics, graphics::Graphics};
use crate::cli::pad_route::PadRoute;
use crate::cli::test_run::silence;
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
        let mut opening = format!("{}\n", crate::cli::identity::text()?);
        let device = os::audio_output_present();
        if let Some(line) = silence(silent_audio, test.is_some(), device) {
            opening.push_str(&format!("{line}\n"));
        }
        std::fs::write(&log, &opening).map_err(|error| format!("{}: {error}", log.display()))?;
        Ok(RunHost {
            silent_audio,
            test,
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
        lift_run::diagnostics::enable();
        let (state, root, log) = (Arc::clone(&self.state), self.root.clone(), self.log.clone());
        // The title's pipeline cache, kept with its package across runs (docs/12 F9).
        let kept = root.join(play::PIPELINE_CACHE);
        let graphics = graphics::create_kept(Some(window), Some(kept));
        self.graphics = Some(Arc::clone(&graphics));
        let devices = Devices {
            graphics,
            pad: self.route.pad(),
            silent_audio: self.silent_audio,
            test: self.test.clone(),
        };
        let withdraw = choice::Withdraw(devices.pad.clone());
        let started = std::thread::Builder::new()
            .name("lift-run".to_owned())
            .spawn(move || {
                let result = lift_run::execute(&root, true, &devices);
                drop(withdraw);
                set(&state, finish_log(&log, result));
            });
        match started {
            Ok(thread) => self.thread = Some(thread),
            Err(error) => {
                let reason = fill(play::NOT_STARTED, &error.to_string());
                set(&self.state, finish_log(&self.log, Err(reason)));
            }
        }
    }
}

/// Never truncate the launch evidence at shutdown. A write failure must leave
/// the guest error in stderr even if the window is already closing.
fn finish_log(log: &Path, result: Result<(), String>) -> String {
    let line = match &result {
        Ok(()) => play::ENDED.to_owned(),
        Err(error) => format!("{}{error}", play::ERROR_PREFIX),
    };
    let written = std::fs::OpenOptions::new()
        .append(true)
        .open(log)
        .and_then(|mut file| writeln!(file, "{line}"));
    if let Err(error) = written {
        let failure = format!("{}{}: {error}; {line}", play::ERROR_PREFIX, log.display());
        eprintln!("{failure}");
        return stop_text(false, &failure, &details(log));
    }
    stop_text(result.is_ok(), &line, &details(log))
}

fn set(state: &Mutex<String>, text: String) {
    if let Ok(mut slot) = state.lock() {
        *slot = text;
    }
}
