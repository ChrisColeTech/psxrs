//! Asynchronous WSI detach: the front must continue pumping messages until it completes.
use crate::cli::lift_run::graphics::Graphics;
use crate::cli::lift_run::graphics::close_progress::{Progress, Stage};
use std::sync::Arc;
use std::thread::JoinHandle;

#[derive(Default)]
pub(super) struct Closing {
    progress: Progress,
    worker: Option<JoinHandle<Result<(), String>>>,
    result: Option<Result<(), String>>,
}

impl Closing {
    pub fn waiting_on(&self) -> &'static str {
        match self.result {
            Some(Ok(())) => "runtime worker after presentation detach",
            None if self.worker.is_none() => "panel before presentation detach",
            _ => "presentation close worker",
        }
    }

    pub fn begin(&mut self, graphics: Option<Arc<Graphics>>) {
        if self.worker.is_some() || self.result.is_some() {
            return;
        }
        let Some(graphics) = graphics else {
            self.result = Some(Ok(()));
            return;
        };
        self.progress = graphics.close_progress().clone();
        self.progress.mark(Stage::Spawning);
        match std::thread::Builder::new()
            .name("presentation close".into())
            .spawn(move || {
                let progress = graphics.close_progress();
                progress.mark(Stage::Worker);
                let result = graphics.close_window();
                progress.mark(if result.is_ok() {
                    Stage::Success
                } else {
                    Stage::Failure
                });
                result
            }) {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                self.progress.mark(Stage::SpawnError);
                self.result = Some(Err(error.to_string()));
            }
        }
    }

    pub fn ready(&mut self) -> Result<bool, String> {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
            && let Some(worker) = self.worker.take()
        {
            self.result = Some(
                worker
                    .join()
                    .unwrap_or_else(|_| Err(crate::constants::play::THREAD_ENDED.into())),
            );
            self.progress.mark(Stage::Joined);
        }
        self.result
            .clone()
            .transpose()
            .map(|result| result.is_some())
    }
}

#[cfg(test)]
#[path = "tests/close_progress.rs"]
mod close_progress;

#[cfg(test)]
mod tests {
    use super::Closing;

    #[test]
    fn the_runtime_is_not_blamed_until_the_close_worker_succeeds() {
        let mut close = Closing::default();
        assert!(close.waiting_on().starts_with("panel"));
        close.worker = Some(std::thread::spawn(|| Ok(())));
        assert_eq!(close.waiting_on(), "presentation close worker");
        while !close.ready().unwrap() {
            std::thread::yield_now();
        }
        assert!(close.waiting_on().starts_with("runtime"));
        close.result = Some(Err("failed detach".into()));
        assert_eq!(close.ready().unwrap_err(), "failed detach");
        assert_eq!(close.waiting_on(), "presentation close worker");
    }
}
