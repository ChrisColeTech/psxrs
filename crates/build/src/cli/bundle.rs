//! The macOS player: `<outdir>/<name>.app`, an application bundle around this program, as
//! Windows' player is `<outdir>/<name>.exe`. The package stays in `<name>_data` beside it (the
//! same layout on both), and the player finds it there (`main.rs`). The bundle carries the
//! game's title and its icon (`icon0.png`, made an `.icns` by `sips`), and is signed ad hoc so
//! the system runs it as one application.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The bundle's `Contents`, `Contents/MacOS` and `Contents/Resources`.
const CONTENTS: &str = "Contents";
const EXECUTABLES: &str = "MacOS";
const RESOURCES: &str = "Resources";

/// Makes (or remakes) `<outdir>/<name>.app` around this program, for the game at `source`.
/// What it can't add (an icon, a signature) is said, not an error: the bundle still runs.
pub fn make(outdir: &Path, name: &str, source: &Path) -> Result<PathBuf, String> {
    let app = outdir.join(format!("{name}.app"));
    let contents = app.join(CONTENTS);
    let (executables, resources) = (contents.join(EXECUTABLES), contents.join(RESOURCES));
    for folder in [&executables, &resources] {
        std::fs::create_dir_all(folder).map_err(|error| at(folder, error))?;
    }
    let player = executables.join(name);
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    std::fs::copy(&me, &player).map_err(|error| at(&player, error))?;
    let game = package::probe(source).ok();
    let icon = game
        .as_ref()
        .and_then(|game| icon(&resources, name, &game.icon_png));
    let plist = contents.join("Info.plist");
    std::fs::write(&plist, info(name, game.as_ref(), icon.as_deref()))
        .map_err(|error| at(&plist, error))?;
    let signed = Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app)
        .output();
    if !signed.is_ok_and(|output| output.status.success()) {
        eprintln!(
            "{}: not signed; it may need right-click Open",
            app.display()
        );
    }
    Ok(app)
}

/// The game's icon as `<name>.icns` in `resources`, by its name there; none when the game has
/// no icon or `sips` can't make one.
fn icon(resources: &Path, name: &str, png: &[u8]) -> Option<String> {
    if png.is_empty() {
        return None;
    }
    let source = resources.join("icon0.png");
    let file = format!("{name}.icns");
    std::fs::write(&source, png).ok()?;
    let made = Command::new("sips")
        .args(["-s", "format", "icns"])
        .arg(&source)
        .arg("--out")
        .arg(resources.join(&file))
        .output();
    let _ = std::fs::remove_file(&source);
    made.is_ok_and(|output| output.status.success())
        .then_some(file)
}

/// `Info.plist`: the executable, the game's title and version, and its icon.
fn info(name: &str, game: Option<&package::Game>, icon: Option<&str>) -> String {
    let title = game.map_or(name, |game| game.title.as_str());
    let version = game.map_or("1.0", |game| game.version.as_str());
    let id = game.map_or(name, |game| game.title_id.as_str());
    let id: String = id
        .chars()
        .filter(|it| it.is_ascii_alphanumeric() || *it == '-')
        .collect();
    let mut keys = vec![
        ("CFBundleExecutable", name.to_owned()),
        ("CFBundleIdentifier", format!("com.psxrs.{id}")),
        ("CFBundleName", name.to_owned()),
        ("CFBundleDisplayName", title.to_owned()),
        ("CFBundlePackageType", "APPL".to_owned()),
        ("CFBundleShortVersionString", version.to_owned()),
        ("CFBundleVersion", version.to_owned()),
        ("NSHighResolutionCapable", String::new()),
    ];
    if let Some(icon) = icon {
        keys.push(("CFBundleIconFile", icon.to_owned()));
    }
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \
         \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n",
    );
    for (key, value) in keys {
        // The one key that is a boolean.
        let value = match key {
            "NSHighResolutionCapable" => "<true/>".to_owned(),
            _ => format!("<string>{}</string>", escape(&value)),
        };
        text.push_str(&format!("  <key>{key}</key>\n  {value}\n"));
    }
    text.push_str("</dict>\n</plist>\n");
    text
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn at(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

#[cfg(test)]
#[path = "tests/bundle.rs"]
mod tests;
