//! Relink host: the selected game's lifted image linked again with the chosen psxrs-build
//! (`psxrs-build relink`, docs/03 §8) after a change to the host, as a build job with its log. The
//! library entry stays as it was; a full build is what changes it.

use super::runs::BuildRun;
use super::{App, Outcome};
use crate::constants::{engine as e, words_build as b, words_contexts as c, words_relink as w};
use crate::model::args;
use crate::model::fill::fill;
use crate::model::game::Game;
use crate::model::path_text::{display, parent};
use crate::services::jobs::{Job, Spec, open_build_log};

impl App {
    /// Relink host is offered for `id`: a game whose build is there.
    pub fn offers_relink(&self, id: &str) -> bool {
        !self.demo && self.lib.find(id).is_some() && self.facts_of(id).has_build
    }

    /// Why `id` cannot be relinked now (the entry's tooltip); None: it can. Whether a build's
    /// objects can be used, only psxrs-build can say: it checks every one when it runs.
    pub fn why_not_relink(&self, id: &str) -> Option<String> {
        let problem = self.build_problem();
        let reason = if !self.offers_relink(id) {
            w::NO_BUILD
        } else if self.builder_busy() {
            w::OTHER_BUILD
        } else if self.is_running(id) {
            w::RUNNING
        } else if !self.tools_checked {
            w::CHECKING
        } else if !problem.is_empty() {
            return Some(problem);
        } else {
            return (!self.tools.relinks).then(|| w::NO_VERB.into());
        };
        Some(reason.into())
    }

    /// Relinks the selected game; a refusal is said (a headless run ends with it).
    pub fn start_relink(&mut self) {
        let Some(game) = self.selected_game().cloned() else {
            return;
        };
        let started = match self.why_not_relink(&game.id) {
            Some(reason) => Err(reason),
            None => self.start_relink_job(game.clone()),
        };
        if let Err(err) = started {
            self.outcomes.push(Outcome::Smoke(false));
            self.message(c::BUILD, w::CANNOT_START, &err, true);
            return;
        }
        self.console.clear();
        self.console
            .push(format!("Output: {}\n", display(&game.build_dir)));
        self.console.title = format!("{} — {}", w::OUTPUT, game.title);
        self.lib.console.visible = true;
        self.refresh_facts();
    }

    fn start_relink_job(&mut self, game: Game) -> Result<(), String> {
        let program = self.tools.path.clone();
        let args = args::relink(&game);
        let log = open_build_log(&game.build_log())?;
        let spec = Spec {
            program: &program,
            args: &args,
            cwd: &parent(&program),
            env: &[],
            log: Some(log),
        };
        let job = Job::start(spec, self.notify.clone())
            .map_err(|err| format!("{}{err}", b::NOT_STARTED))?;
        self.build = Some(BuildRun {
            job,
            game,
            relink: true,
            error: String::new(),
        });
        self.set_progress(e::STARTING, 0, 0);
        Ok(())
    }

    /// A relink's end: nothing of the library entry changes (psxrs-build's own lines say why it
    /// was refused or failed).
    pub(super) fn finish_relink(&mut self, run: BuildRun, code: Option<i32>) {
        let ok = code == Some(0) && !run.job.cancelled();
        let detail = if run.job.cancelled() {
            w::CANCELLED.to_string()
        } else if ok {
            w::DONE.to_string()
        } else if code == Some(e::EXIT_BAD_ARGUMENTS) {
            // psxrs-build was replaced by one without the verb after it was checked
            w::NO_VERB.to_string()
        } else {
            fill(w::FAILED, &[&code.unwrap_or(-1).to_string()])
        };
        run.job.log_line(&detail);
        if !ok && !self.interactive {
            // no output panel in a headless run: psxrs-build's reason is printed
            let mut lines = self.console.lines.iter().rev();
            let said = lines.find_map(|line| line.strip_prefix(e::PSXRS_ERROR));
            let said = said.filter(|_| code != Some(e::EXIT_BAD_ARGUMENTS));
            let reason = said.unwrap_or(&detail).to_string();
            self.message(c::BUILD, "", &reason, true);
        }
        self.console.push(format!("\n{detail}"));
        self.console.title = if ok {
            w::OUTPUT_COMPLETE
        } else {
            w::OUTPUT_STOPPED
        }
        .into();
        self.bar = None;
        self.job_label = if ok { w::JOB_DONE } else { w::JOB_STOPPED }.into();
        self.refresh_facts();
        if self.closing {
            self.close_now = true;
        }
        self.outcomes.push(Outcome::Smoke(ok));
    }
}
