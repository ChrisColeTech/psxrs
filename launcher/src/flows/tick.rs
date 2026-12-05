//! Each frame's work: the tools check, the engine run's events, the running-games watch.

use super::App;
use super::surface::Surface;
use crate::constants::timing;
use crate::model::path_text::native;
use crate::services::platform;
use std::time::{Duration, Instant};

impl App {
    pub fn tick(&mut self) {
        if let Some(t) = self.tools_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            (self.tools, self.tools_checked, self.tools_rx) = (t, true, None);
            self.refresh_facts();
            // Settings opened before psxrs-build was found: its field shows the one found
            let found = native(&self.tools.path);
            for s in &mut self.surfaces {
                if let Surface::Settings(d) = s
                    && d.psxrs_build.trim().is_empty()
                {
                    d.psxrs_build = found.clone();
                }
            }
        }
        self.drain_build();
        if !self.demo && self.last_poll.elapsed() >= Duration::from_millis(timing::POLL_MS) {
            self.last_poll = Instant::now();
            let detected = platform::find_running_games(&self.lib.games);
            if detected != self.running {
                self.running = detected;
                self.fix_selection();
            }
            self.refresh_facts();
        }
    }

    /// An engine run is going (the UI keeps repainting for its events).
    pub fn working(&self) -> bool {
        self.build.is_some() || self.tools_rx.is_some()
    }

    /// Waits, ticking, until no engine run is left (command-line verbs, tests).
    pub fn wait_idle(&mut self, limit: Duration) -> bool {
        let start = Instant::now();
        while self.working() {
            if start.elapsed() > limit {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
            self.tick();
        }
        true
    }
}
