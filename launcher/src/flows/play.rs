//! Play and Stop: the guards and the detached start of the game's player (docs/03 §5: `<name>.exe`
//! with no arguments, working directory its build folder; it keeps its own settings).

use super::App;
use crate::constants::{words_contexts as c, words_play as w};
use crate::model::dates;
use crate::model::game::Game;
use crate::services::platform;

impl App {
    pub fn play(&mut self) {
        let Some(id) = self.selected_id() else { return };
        let f = self.facts_of(&id);
        if self.demo || !f.playable() || self.busy(&id) {
            return;
        }
        self.launch();
    }

    /// Enter / double-click: Play when it can, else Properties > Build.
    pub fn activate(&mut self) {
        let Some(id) = self.selected_id() else { return };
        if self.facts_of(&id).playable() {
            self.play()
        } else {
            self.show_properties(1)
        }
    }

    /// Starts the player detached; records its pid and when it was played.
    fn launch(&mut self) {
        let Some(game) = self.selected_game().cloned() else {
            return;
        };
        let target = match Self::play_target(&game) {
            Ok(path) => path,
            Err(err) => {
                self.message(c::PLAY, w::NOT_LAUNCHED, &err, true);
                return;
            }
        };
        match platform::launch_detached(&target, &game.build_dir, &[]) {
            Err(err) => self.message(c::PLAY, w::NOT_LAUNCHED, &err, true),
            Ok(pid) => {
                self.running.insert(game.id.clone(), pid);
                if let Some(g) = self.lib.find_mut(&game.id) {
                    g.last_played = Some(dates::now());
                }
                self.save();
                self.job_label = w::LAUNCHED.into();
            }
        }
    }

    /// The path the game runs as: the player, or, on macOS, the executable inside its `.app`
    /// bundle (docs/13 §8), made first.
    fn play_target(game: &Game) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            crate::services::app_bundle::ensure(game)
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(game.executable())
        }
    }

    /// Cancels the selected game's build, or asks the running game to close (never forces).
    pub fn stop(&mut self) {
        let Some(id) = self.selected_id() else { return };
        if self.is_building(&id) {
            self.cancel_build();
            return;
        }
        let Some(pid) = self.running.get(&id).copied() else {
            return;
        };
        let exe = self
            .lib
            .find(&id)
            .map(|g| g.executable())
            .unwrap_or_default();
        if platform::request_close(pid, &exe) {
            self.job_label = w::CLOSE_ASKED.into();
        } else {
            self.message(c::STOP, w::NO_CLOSE_TITLE, w::NO_CLOSE, false);
        }
    }
}
