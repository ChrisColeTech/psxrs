//! Settings (`showSettings`): a Draft of the launcher's settings. Appearance previews live and Cancel
//! restores it; Apply checks a build is not running for the engine and build defaults, and that a
//! chosen psxrs-build exists.

use super::App;
use super::surface::Surface;
use crate::constants::{engine as e, words_contexts as c, words_settings as w};
use crate::model::fill::fill;
use crate::model::path_text::{absolute, from_native, native, same_path};
use crate::services::files;

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsDraft {
    pub tab: usize,
    pub psxrs_build: String,
    pub output_root: String,
    pub jobs: i64,
    pub color_mode: String,
    pub accent: String,
    pub show_background: bool,
}

impl App {
    pub fn show_settings(&mut self, tab: usize) {
        let l = &self.lib;
        let draft = SettingsDraft {
            tab: tab.min(w::SETTINGS_TABS.len() - 1),
            // the psxrs-build in use: the one chosen, else the one found
            psxrs_build: native(if l.psxrs_build.is_empty() {
                &self.tools.path
            } else {
                &l.psxrs_build
            }),
            output_root: l.output_root.clone(),
            jobs: l.jobs,
            color_mode: self.appearance.0.clone(),
            accent: self.appearance.1.clone(),
            show_background: l.show_background,
        };
        self.surfaces.push(Surface::Settings(Box::new(draft)));
    }

    /// Cancel, Escape or the X: the appearance as it was saved.
    pub fn cancel_settings(&mut self) {
        self.appearance = (self.lib.color_mode.clone(), self.lib.accent_color.clone());
    }

    /// Apply: true when the window closes.
    pub fn apply_settings(&mut self, s: &SettingsDraft) -> bool {
        let chosen = choice(&s.psxrs_build, &self.lib.psxrs_build, &self.tools.path);
        let engine_changed = s.output_root != self.lib.output_root
            || s.jobs != self.lib.jobs
            || chosen != self.lib.psxrs_build;
        if self.builder_busy() && engine_changed {
            self.message(c::SETTINGS, w::BUSY_TITLE, w::BUSY, false);
            return false;
        }
        if !chosen.is_empty() && chosen != self.lib.psxrs_build && !files::exists(&chosen) {
            let text = fill(w::PSXRS_MISSING, &[e::EXECUTABLE_SUFFIX]);
            self.message(c::SETTINGS, w::PSXRS_MISSING_TITLE, &text, true);
            return false;
        }
        let l = &mut self.lib;
        l.psxrs_build = if chosen.is_empty() {
            String::new()
        } else {
            absolute(&chosen)
        };
        (l.output_root, l.jobs, l.show_background) = (
            from_native(s.output_root.trim()),
            s.jobs.clamp(1, 64),
            s.show_background,
        );
        (l.color_mode, l.accent_color) = (s.color_mode.clone(), s.accent.clone());
        self.appearance = (s.color_mode.clone(), s.accent.clone());
        self.save();
        self.refresh_tools();
        true
    }
}

/// The engine field's choice: what it shows, except that the psxrs-build found, left as shown with
/// none saved, is no choice and stays found (a moved release finds its own).
fn choice(field: &str, saved: &str, found: &str) -> String {
    let chosen = from_native(field.trim());
    if saved.is_empty() && same_path(&chosen, found) {
        String::new()
    } else {
        chosen
    }
}
