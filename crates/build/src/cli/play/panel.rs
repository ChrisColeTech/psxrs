//! The panel of a stopped run, shown over its last frame. A thread of its own presents it, so the
//! window's thread never waits for the device, which may be busy or lost.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use front::model::{Shows, VideoFrame};

/// How long to wait before trying again when the window could not show the panel (it has no area
/// while it is minimised, or its size just changed).
const AGAIN: Duration = Duration::from_millis(250);

pub struct StopPanel {
    shows: Arc<Mutex<Shows>>,
    pictures: Option<Sender<VideoFrame>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Default for StopPanel {
    fn default() -> Self {
        Self {
            shows: Arc::new(Mutex::new(Shows::PanelWaiting)),
            pictures: None,
            worker: None,
        }
    }
}

impl StopPanel {
    pub fn close(&mut self) {
        self.pictures = None;
    }

    pub fn stopped(&mut self) -> bool {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            return false;
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        true
    }
    /// What the window of a stopped run shows.
    pub fn shows(&self) -> Shows {
        lock(&self.shows).clone()
    }

    /// Hands over the newest picture. The first one starts the thread, which shows each with
    /// `present` (false: the window could not show it yet) until one fails.
    pub fn show(
        &mut self,
        picture: VideoFrame,
        present: impl Fn(&VideoFrame) -> Result<bool, String> + Send + 'static,
    ) {
        if self.pictures.is_none() {
            let (sender, receiver) = channel();
            let shows = Arc::clone(&self.shows);
            let started = std::thread::Builder::new()
                .name("stop panel".to_owned())
                .spawn(move || run(&receiver, &shows, present));
            match started {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => *lock(&self.shows) = Shows::PanelFailed(error.to_string()),
            }
            self.pictures = Some(sender);
        }
        if let Some(pictures) = &self.pictures {
            // The thread has ended only after a failure, which `shows` says.
            let _ = pictures.send(picture);
        }
    }
}

fn run(
    pictures: &Receiver<VideoFrame>,
    shows: &Mutex<Shows>,
    present: impl Fn(&VideoFrame) -> Result<bool, String>,
) {
    while let Ok(mut picture) = pictures.recv() {
        loop {
            // Only the newest is worth showing.
            picture = pictures.try_iter().last().unwrap_or(picture);
            match present(&picture) {
                Ok(true) => {
                    *lock(shows) = Shows::Panel;
                    break;
                }
                Ok(false) => {}
                Err(error) => {
                    eprintln!("the stop panel could not be shown: {error}");
                    *lock(shows) = Shows::PanelFailed(error);
                    return;
                }
            }
            match pictures.recv_timeout(AGAIN) {
                Ok(newer) => picture = newer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn lock(shows: &Mutex<Shows>) -> MutexGuard<'_, Shows> {
    // Each change replaces the whole value, so a poisoned lock still holds a good one.
    shows.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "tests/panel.rs"]
mod tests;
