//! The engine run the main window keeps: a build or a relink (one at a time).

use crate::model::game::Game;
use crate::services::jobs::Job;

pub struct BuildRun {
    pub job: Job,
    /// the game as it was handed to the build
    pub game: Game,
    /// Relink host (`relink`): the image linked again; the library entry is not touched
    pub relink: bool,
    /// the reason psxrs-build gave on its `@result\terror` line, shown when the run fails
    pub error: String,
}
