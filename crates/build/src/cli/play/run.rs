//! The run inside a player's window: `<this program> lift-run <package>` past the startup
//! boundary (`PSXRS_X5_CONTINUE`), its output in lift-run.log, and the sentence the window shows
//! for it: running, or where it stopped (read from lift-run's own error line).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use front::model::{FrontHost, Key};

use crate::constants::play;

pub struct RunHost {
    state: Arc<Mutex<String>>,
    child: Arc<Mutex<Option<Child>>>,
}

impl RunHost {
    /// Starts the run and a watcher that turns its end into the window's sentence.
    pub fn start(root: &Path, logs: &Path) -> RunHost {
        let host = RunHost {
            state: Arc::new(Mutex::new(play::RUNNING.to_owned())),
            child: Arc::new(Mutex::new(None)),
        };
        let log = logs.join(play::RUN_LOG);
        match spawn(root, &log) {
            Err(error) => set(&host.state, fill(play::NOT_STARTED, &error)),
            Ok(child) => {
                if let Ok(mut slot) = host.child.lock() {
                    *slot = Some(child);
                }
                let (state, child) = (Arc::clone(&host.state), Arc::clone(&host.child));
                std::thread::spawn(move || watch(&state, &child, &log));
            }
        }
        host
    }

    /// The window closed: a run still going ends with it.
    pub fn stop(&self) {
        if let Ok(mut slot) = self.child.lock()
            && let Some(child) = slot.as_mut()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn(root: &Path, log: &PathBuf) -> Result<Child, String> {
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let file = std::fs::File::create(log).map_err(|error| format!("{}: {error}", log.display()))?;
    let copy = file.try_clone().map_err(|error| error.to_string())?;
    Command::new(me)
        .arg("lift-run")
        .arg(root)
        .current_dir(root)
        .env(play::CONTINUE_ENV, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(copy))
        .spawn()
        .map_err(|error| error.to_string())
}

fn watch(state: &Mutex<String>, child: &Mutex<Option<Child>>, log: &Path) {
    loop {
        let ended = match child.lock() {
            Ok(mut slot) => match slot.as_mut().map(Child::try_wait) {
                Some(Ok(Some(status))) => Some(status.success()),
                Some(Ok(None)) => None,
                _ => return,
            },
            Err(_) => return,
        };
        if let Some(success) = ended {
            let output = std::fs::read_to_string(log).unwrap_or_default();
            set(state, stop_text(success, &output));
            return;
        }
        std::thread::sleep(Duration::from_millis(play::POLL_MS));
    }
}

/// The window's sentence for a finished run: where it stopped, by lift-run's last error line.
pub fn stop_text(success: bool, output: &str) -> String {
    if success {
        return format!("{} {}", play::ENDED, play::DETAILS);
    }
    let reason = output
        .lines()
        .rev()
        .find_map(|line| line.trim_end().strip_prefix(play::ERROR_PREFIX))
        .unwrap_or("lift-run exited without a reason");
    // `Unimplemented <library>:<nid>:<name>[: <detail>]` names the function the run stopped at
    let unimplemented = reason
        .strip_prefix(play::STOPPED_AT)
        .and_then(|at| at.strip_prefix(play::UNIMPLEMENTED))
        .and_then(|at| at.split(':').nth(2))
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let stop = match unimplemented {
        Some(play::GPU_BOUNDARY) => play::STOP_GPU.to_owned(),
        Some(name) => fill(play::STOP_UNIMPLEMENTED, name),
        None => fill(play::STOP_OTHER, reason),
    };
    format!("{stop} {}", play::DETAILS)
}

fn fill(template: &str, value: &str) -> String {
    template.replacen("{}", value, 1)
}

fn set(state: &Mutex<String>, text: String) {
    if let Ok(mut slot) = state.lock() {
        *slot = text;
    }
}

impl FrontHost for RunHost {
    fn focus_changed(&mut self, _focused: bool) {}

    fn key_down(&mut self, _key: Key) {}

    fn button_changed(&mut self, _device: &str, _button: input::Button, _pressed: bool) {}

    fn touch_changed(&mut self, _x: u32, _y: u32, _pressed: bool) {}

    fn quit_requested(&mut self) {}

    fn run_state(&mut self) -> Option<String> {
        self.state.lock().ok().map(|text| text.clone())
    }
}

#[cfg(test)]
#[path = "tests/run.rs"]
mod tests;
