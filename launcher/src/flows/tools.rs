//! The engine: finding psxrs-build and asking its doctor off the UI thread, the engine badge,
//! `--psxrs-build`.

use super::App;
use crate::constants::{timing, words_build as w};
use crate::model::path_text::absolute;
use crate::services::toolchain::{self, Toolchain};
use std::sync::mpsc::channel;
use std::time::Duration;

impl App {
    /// Finds psxrs-build and asks its doctor and contract on a worker thread.
    pub fn refresh_tools(&mut self) {
        let (tx, rx) = channel();
        let (chosen, notify) = (self.lib.psxrs_build.clone(), self.notify.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Self::find_tools(&chosen));
            notify();
        });
        self.tools_rx = Some(rx);
    }
    /// The same, waited for (command-line verbs).
    pub fn refresh_tools_now(&mut self) {
        (self.tools, self.tools_checked, self.tools_rx) =
            (Self::find_tools(&self.lib.psxrs_build), true, None);
        self.refresh_facts();
    }
    fn find_tools(chosen: &str) -> Toolchain {
        toolchain::check(chosen, Duration::from_millis(timing::PSXRS_CHECK_MS))
    }

    /// What keeps psxrs-build from building; empty when nothing does (or while it is being checked).
    pub fn tool_problem(&self) -> String {
        let p = if self.tools_checked {
            self.tools.problem()
        } else {
            String::new()
        };
        if p.is_empty() {
            p
        } else {
            format!("{}{p}", w::PROBLEM_PREFIX)
        }
    }
    /// The engine badge: "Checking…", "Engine ready" or "Setup needed".
    pub fn badge(&self) -> (&'static str, bool) {
        match (self.tools_checked, self.tool_problem().is_empty()) {
            (false, _) => (w::BADGE_CHECKING, true),
            (true, true) => (w::BADGE_READY, true),
            (true, false) => (w::BADGE_PROBLEM, false),
        }
    }
    /// Settings > Engine > Status and the badge's popup: psxrs-build's line.
    pub fn health_text(&self) -> String {
        if self.tools_checked {
            self.tools.status()
        } else {
            w::BADGE_CHECKING.into()
        }
    }
    /// Settings > Engine > Checks: what psxrs-build's doctor said.
    pub fn doctor_text(&self) -> String {
        match (
            &self.tools.doctor,
            self.tools_checked && self.tools_rx.is_none(),
        ) {
            (_, false) => w::DOCTOR_CHECKING.into(),
            (None, true) => w::DOCTOR_NO_ENGINE.into(),
            (Some(d), true) => d.summary(),
        }
    }

    /// `--psxrs-build`: saved; empty = found (`PSXRS_BUILD`, or psxrs-build beside the launcher).
    pub fn set_psxrs_build(&mut self, path: &str) {
        self.lib.psxrs_build = if path.is_empty() {
            String::new()
        } else {
            absolute(path)
        };
        self.save();
    }
}
