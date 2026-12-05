//! psxrs-build's arguments (docs/03 §3): a build, a relink, a source's card.

use super::game::Game;
use super::path_text::native;

pub const DOCTOR: &str = "doctor";
/// psxrs-build lists its verbs; the launcher looks for `RELINK` there.
pub const CONTRACT: &str = "contract";
pub const RELINK: &str = "relink";

/// `build <src> --outdir <dir> -o <name> --jobs <n> --machine`; the game's own workers over the
/// launcher default, 1 to 64.
pub fn build(game: &Game, jobs: i64) -> Vec<String> {
    let n = if game.workers != 0 {
        game.workers
    } else {
        jobs
    }
    .clamp(1, 64);
    vec![
        "build".into(),
        native(&game.source),
        "--outdir".into(),
        native(&game.build_dir),
        "-o".into(),
        game.output_name.clone(),
        "--jobs".into(),
        n.to_string(),
        "--machine".into(),
    ]
}

/// `relink --outdir <dir> -o <name> --machine`: the built game linked again with this psxrs-build
/// from its kept objects (no source or workers: nothing is opened or compiled).
pub fn relink(game: &Game) -> Vec<String> {
    let dir = native(&game.build_dir);
    [
        RELINK,
        "--outdir",
        &dir,
        "-o",
        &game.output_name,
        "--machine",
    ]
    .map(String::from)
    .to_vec()
}

/// `info <source> --icon <png>`: a source's card (title, title ID, version; the icon written).
pub fn info(source: &str, icon: &str) -> Vec<String> {
    vec!["info".into(), native(source), "--icon".into(), native(icon)]
}
