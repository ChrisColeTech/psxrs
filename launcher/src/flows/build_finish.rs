//! A build's end: its outcome, the library entry, the card's icon; and cancelling.

use super::runs::BuildRun;
use super::{App, Outcome};
use crate::constants::{engine as e, timing, words_build as w};
use crate::model::dates;
use crate::model::fill::fill;
use crate::services::build_facts;
use crate::services::jobs::JobEvent;

impl App {
    pub(super) fn drain_build(&mut self) {
        let Some(run) = self.build.as_mut() else {
            return;
        };
        let events = run.job.drain(timing::EVENTS_PER_FRAME);
        let mut exit = None;
        for event in events {
            match event {
                JobEvent::Line(line) => {
                    if let Some(shown) = self.build_line(line) {
                        self.console.push(shown);
                    }
                }
                JobEvent::Exited(code) => exit = Some(code),
            }
        }
        // the run is taken only once it has ended
        if let Some(run) = exit.and_then(|code| self.build.take().map(|run| (run, code))) {
            self.finish_build(run.0, run.1);
        }
    }

    /// The outcome's detail line, checking the files on success. psxrs's player keeps its own
    /// settings beside it (docs/03 §4): nothing is written into the build.
    pub(super) fn outcome(run: &BuildRun, code: Option<i32>, failed: &str) -> (bool, String) {
        if run.job.cancelled() {
            return (false, w::CANCELLED.into());
        }
        if code != Some(0) {
            let head = fill(failed, &[&code.unwrap_or(-1).to_string()]);
            return match run.error.is_empty() {
                true => (false, head),
                false => (false, format!("{head}\n{}", run.error)),
            };
        }
        let mut game = run.game.clone();
        (game.built_source, game.build_incomplete) = (game.source.clone(), false);
        if !build_facts::has_build(&game) {
            return (false, w::MISSING_FILES.into());
        }
        (true, w::DONE.into())
    }

    fn finish_build(&mut self, run: BuildRun, code: Option<i32>) {
        if run.relink {
            return self.finish_relink(run, code);
        }
        let (ok, detail) = Self::outcome(&run, code, w::FAILED);
        run.job.log_line(&detail);
        let id = run.game.id.clone();
        if let Some(g) = self.lib.find_mut(&id)
            && ok
        {
            (g.built_source, g.build_incomplete) = (g.source.clone(), false);
            g.last_built = Some(dates::now());
        }
        self.save();
        self.console.push(format!("\n{detail}"));
        self.console.title = if ok {
            w::OUTPUT_COMPLETE
        } else {
            w::OUTPUT_STOPPED
        }
        .into();
        self.bar = None;
        self.job_label = if ok { w::JOB_COMPLETE } else { w::JOB_STOPPED }.into();
        self.refresh_facts();
        if self.closing {
            self.close_now = true;
        }
        self.outcomes.push(Outcome::Smoke(ok));
    }

    /// Cancel build: the whole process tree ends.
    pub(super) fn cancel_build(&mut self) {
        if let Some(b) = &self.build {
            b.job.cancel();
        }
        self.set_progress(e::STOPPING, 0, 0);
    }

    /// The window closing during a build: confirmed, the build cancelled, closed when it ends.
    pub(super) fn close_after_cancel(&mut self) {
        self.closing = true;
        self.cancel_build();
    }

    pub fn request_close(&mut self) {
        if self.build.is_none() {
            self.close_now = true;
        } else if !self.closing {
            self.ask_close();
        }
    }

    /// The question a close during a build asks (also `--show-window close-build`, a capture).
    pub fn ask_close(&mut self) {
        let ask = super::surface::Ask::new(w::CLOSE_TITLE, w::CLOSE_TEXT, "", w::CLOSE_VERB);
        self.question(ask, super::Action::ConfirmClose, None, false);
    }
}
