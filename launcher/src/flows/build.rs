//! Starting a build (docs/03 §3): its checks in order, the log, the run of psxrs-build.

use super::App;
use super::Outcome;
use super::runs::BuildRun;
use super::view_state::BuildProgress;
use crate::constants::{engine as e, words_build as w, words_contexts as c};
use crate::model::args;
use crate::model::game::Game;
use crate::model::names::output_name_for;
use crate::model::output_lines;
use crate::model::path_text::{display, parent};
use crate::services::jobs::{Job, Spec, open_build_log};
use crate::services::{files, sources};

impl App {
    pub fn start_build(&mut self) {
        let Some(id) = self.selected_id() else { return };
        if self.demo || self.is_running(&id) {
            return;
        }
        if let Some(g) = self.lib.find_mut(&id) {
            // a name from an older library keeps step with what psxrs-build writes
            g.output_name = output_name_for(&g.output_name);
        }
        let Some(game) = self.lib.find(&id).cloned() else {
            return;
        };
        if let Err(err) = self.start_build_job(game.clone()) {
            self.outcomes.push(Outcome::Smoke(false));
            self.message(c::BUILD, w::CANNOT_START, &err, true);
            self.refresh_facts();
            return;
        }
        if let Some(g) = self.lib.find_mut(&id) {
            g.build_incomplete = true;
        }
        self.save();
        self.console.clear();
        self.console.push(format!(
            "Source: {}\nOutput: {}\n",
            display(&game.source),
            display(&game.build_dir)
        ));
        self.console.title = format!("{} — {}", w::OUTPUT, game.title);
        self.lib.console.visible = true;
        self.refresh_facts();
    }

    /// Why nothing can build here; empty when it can (psxrs-build was found).
    pub fn build_problem(&self) -> String {
        self.tools.problem()
    }

    fn check_build(&self, next: &Game) -> Result<(), String> {
        if self.build.is_some() {
            return Err(w::BUSY.into());
        }
        let problem = self.build_problem();
        if !problem.is_empty() {
            return Err(problem);
        }
        sources::valid_source(&next.source)?;
        if !files::make_dir(&next.build_dir) {
            return Err(w::NO_FOLDER.into());
        }
        Ok(())
    }

    fn start_build_job(&mut self, next: Game) -> Result<(), String> {
        self.check_build(&next)?;
        let build_args = args::build(&next, self.lib.jobs);
        let log = open_build_log(&next.build_log())?;
        let spec = Spec {
            program: &self.tools.path,
            args: &build_args,
            cwd: &parent(&self.tools.path),
            env: &[],
            log: Some(log),
        };
        let job = Job::start(spec, self.notify.clone())
            .map_err(|err| format!("{}{err}", w::NOT_STARTED))?;
        self.build = Some(BuildRun {
            job,
            game: next,
            relink: false,
            error: String::new(),
        });
        self.set_progress(e::STARTING, 0, 0);
        Ok(())
    }

    pub(super) fn set_progress(&mut self, phase: &str, current: i64, total: i64) {
        self.progress = BuildProgress {
            phase: phase.into(),
            current,
            total,
        };
        self.job_label = if total != 0 {
            format!("{phase}  {current}/{total}")
        } else {
            phase.into()
        };
        self.bar = Some((current, total));
    }

    /// The card's primary button: Stop / Cancel build, else Play when it is built, else Build.
    pub fn card_action(&mut self, id: &str) {
        self.select(id);
        if self.demo || self.lib.find(id).is_none() {
            return;
        }
        if self.busy(id) {
            self.stop();
        } else if self.facts_of(id).playable() {
            self.play();
        } else {
            self.start_build();
        }
    }

    /// Reads one output line of the run: progress, the reason of a failure; what is shown.
    pub(super) fn build_line(&mut self, line: String) -> Option<String> {
        if let Some((phase, c, t)) = output_lines::progress(&line) {
            if self.build.as_ref().is_some_and(|b| !b.job.cancelled()) {
                self.set_progress(&phase, c, t);
            }
        } else if let Some(reason) = output_lines::result_error(&line)
            && let Some(b) = self.build.as_mut()
        {
            b.error = reason.to_string();
        }
        if line.starts_with('@') {
            None
        } else {
            Some(line)
        }
    }
}
