//! The game's minimal `.app` bundle (docs/13 §8, D-M2): `Contents/Info.plist` and, in
//! `Contents/MacOS`, relative symlinks to the player, its package and its `.host` folder. The player
//! is launched there so LaunchServices sees a real app; the launcher spawns the bundle's executable.
//! `proc_pidpath` resolves the player symlink, so a running game still reports its bare path.
//!
//! The bundle holds no copy of the game: three symlinks and a plist, all root-relative so the bundle
//! stays relocatable. ad-hoc signing is the player's own linker signature; no `codesign` step runs.

use crate::constants::bundle as b;
use crate::constants::engine as e;
use crate::model::game::Game;
use crate::model::path_text::{join, native};
use crate::services::files::write_atomic;

/// The bundle's identifier: `com.psxrs.` then the output name, lower-cased with every character
/// that is not alphanumeric replaced by `-` (a valid reverse-DNS bundle id).
fn bundle_id(name: &str) -> String {
    let body: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{}.{}", b::IDENTIFIER_PREFIX, body)
}

/// The minimal `Info.plist` (no DOCTYPE: LaunchServices accepts it, verified 2026-12-07, and a
/// doctype line would not fit the 100-column rule).
fn plist_text(game: &Game) -> String {
    let id = bundle_id(&game.output_name);
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<plist version=\"1.0\">\n<dict>\n");
    for (key, value) in [
        (b::KEY_EXECUTABLE, game.output_name.as_str()),
        (b::KEY_IDENTIFIER, id.as_str()),
        (b::KEY_NAME, game.output_name.as_str()),
        (b::KEY_PACKAGE, b::PACKAGE_TYPE),
        (b::KEY_VERSION, b::INFO_VERSION),
        (b::KEY_MIN_SYSTEM, b::MIN_SYSTEM),
    ] {
        s.push_str(&format!("\t<key>{key}</key>\n\t<string>{value}</string>\n"));
    }
    s.push_str(&format!("\t<key>{}</key>\n\t<true/>\n", b::KEY_RETINA));
    s.push_str("</dict>\n</plist>\n");
    s
}

/// A symlink `dir/name` -> `target`, replacing whatever was there (a stale link or file).
fn link(dir: &str, name: &str, target: &str) -> Result<(), String> {
    let path = join(dir, name);
    let _ = std::fs::remove_file(&path);
    std::os::unix::fs::symlink(target, &path).map_err(|error| format!("{}: {error}", native(&path)))
}

/// Makes the game's `.app` bundle, or refreshes its links if it is there, and returns the path to
/// launch: the player inside the bundle. The real `<name>_data.host` folder is created so the
/// bundle's symlink to it resolves on the first play.
pub fn ensure(game: &Game) -> Result<String, String> {
    let macos = join(&join(&game.app_bundle(), b::CONTENTS), b::MACOS);
    std::fs::create_dir_all(&macos).map_err(|error| format!("{}: {error}", native(&macos)))?;
    let plist = join(&join(&game.app_bundle(), b::CONTENTS), b::INFO_PLIST);
    write_atomic(&plist, plist_text(game).as_bytes())
        .map_err(|error| format!("{}: {error}", native(&plist)))?;
    let data = format!("{}_data", game.output_name);
    link(
        &macos,
        &game.output_name,
        &format!("{}/{}", b::RELATIVE, game.output_name),
    )?;
    link(&macos, &data, &format!("{}/{data}", b::RELATIVE))?;
    let host = format!("{data}{}", e::HOST_SUFFIX);
    let host_dir = game.host_dir();
    std::fs::create_dir_all(&host_dir)
        .map_err(|error| format!("{}: {error}", native(&host_dir)))?;
    link(&macos, &host, &format!("{}/{host}", b::RELATIVE))?;
    Ok(game.app_executable())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(dir: &str) -> Game {
        let g = Game {
            id: "g".into(),
            title: "First Light".into(),
            output_name: "First Light".into(),
            build_dir: dir.into(),
            ..Game::default()
        };
        std::fs::create_dir_all(g.data_dir()).unwrap();
        std::fs::write(g.executable(), b"player").unwrap();
        g
    }

    #[test]
    fn ensure_writes_the_bundle_and_its_links() {
        let t = tempfile::tempdir().unwrap();
        let d = native(&t.path().to_string_lossy());
        let g = game(&d);
        let started = ensure(&g).unwrap();
        assert!(started.ends_with("/First Light.app/Contents/MacOS/First Light"));
        let plist =
            std::fs::read_to_string(format!("{d}/First Light.app/Contents/Info.plist")).unwrap();
        assert!(plist.contains("<string>First Light</string>"), "{plist}");
        assert!(
            plist.contains("<string>com.psxrs.first-light</string>"),
            "{plist}"
        );
        let macos = format!("{d}/First Light.app/Contents/MacOS");
        for (name, tail) in [
            ("First Light", "First Light"),
            ("First Light_data", "First Light_data"),
            ("First Light_data.host", "First Light_data.host"),
        ] {
            let target = std::fs::read_link(format!("{macos}/{name}")).unwrap();
            assert_eq!(
                target.to_string_lossy(),
                format!("../../../{tail}"),
                "{name}"
            );
        }
        assert!(std::path::Path::new(&g.host_dir()).is_dir());
        assert_eq!(ensure(&g).unwrap(), started);
    }

    #[test]
    fn bundle_id_lowers_and_dashes_the_name() {
        assert_eq!(bundle_id("First Light"), "com.psxrs.first-light");
        assert_eq!(bundle_id("TETRIS_FOREVER"), "com.psxrs.tetris-forever");
        assert_eq!(
            bundle_id("inFAMOUS-Second.Son"),
            "com.psxrs.infamous-second-son"
        );
    }
}
