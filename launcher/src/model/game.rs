//! A library entry and what follows from it without looking at the disk: its files' names and its
//! format (docs/03 §4: `<name>.exe` beside `<name>_data`, the player's files in `<name>_data.host`).

use super::path_text::{ends_with_ci, join};
use crate::constants::engine as e;
use chrono::NaiveDateTime;
use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub id: String,
    pub title: String,
    /// the `.pkg` or the game folder psxrs-build reads
    pub source: String,
    pub build_dir: String,
    pub output_name: String,
    pub cover: String,
    pub background: String,
    /// the source the build was made from (a build of another source is not this game's)
    pub built_source: String,
    pub build_incomplete: bool,
    /// compiler workers for this game; 0: the launcher's default
    pub workers: i64,
    pub last_played: Option<NaiveDateTime>,
    pub last_built: Option<NaiveDateTime>,
    /// the title ID its package or folder carries (`psxrs-build info` at Add game)
    pub title_id: String,
    /// keys this launcher does not know, written back unchanged
    pub extra: Map<String, Value>,
}

impl Game {
    /// The player: psxrs-build itself under the game's name.
    pub fn executable(&self) -> String {
        join(
            &self.build_dir,
            &format!("{}{}", self.output_name, e::EXECUTABLE_SUFFIX),
        )
    }
    /// The game's minimal `.app` bundle (docs/13 §8): the player wrapped for LaunchServices.
    #[cfg(target_os = "macos")]
    pub fn app_bundle(&self) -> String {
        join(
            &self.build_dir,
            &format!(
                "{}{}",
                self.output_name,
                crate::constants::bundle::APP_SUFFIX
            ),
        )
    }
    /// The executable inside that bundle (`Contents/MacOS/<name>`), a symlink to the player, where
    /// the launcher starts the game.
    #[cfg(target_os = "macos")]
    pub fn app_executable(&self) -> String {
        let contents = join(&self.app_bundle(), crate::constants::bundle::CONTENTS);
        let macos = join(&contents, crate::constants::bundle::MACOS);
        join(&macos, &self.output_name)
    }
    /// The package: the lifted image and the manifest.
    pub fn data_dir(&self) -> String {
        join(&self.build_dir, &format!("{}_data", self.output_name))
    }
    /// Where the player keeps psxrs.ini, run.log and lift-run.log.
    pub fn host_dir(&self) -> String {
        join(
            &self.build_dir,
            &format!("{}_data{}", self.output_name, e::HOST_SUFFIX),
        )
    }
    pub fn run_log(&self) -> String {
        join(&self.host_dir(), e::RUN_LOG)
    }
    /// The player's own settings (window, frame cap, controls).
    pub fn settings_file(&self) -> String {
        join(&self.host_dir(), e::PLAYER_SETTINGS)
    }
    pub fn build_log(&self) -> String {
        join(&self.build_dir, &format!("{}.build.log", self.output_name))
    }
    pub fn format(&self) -> &'static str {
        if ends_with_ci(&self.source, ".pkg") {
            "PKG"
        } else {
            "GAME FOLDER"
        }
    }
}
