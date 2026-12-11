use std::path::Path;

use super::{info, make};

/// A build's macOS player is `<name>.app` with the executable its plist names; without a game
/// to read, it still runs, under the build's name.
#[test]
fn a_bundle_holds_the_player_its_plist_names() {
    let outdir = std::env::temp_dir().join(format!("psxrs-bundle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outdir);
    let app = make(&outdir, "Game", Path::new("/no/such/source")).expect("made");
    assert_eq!(app, outdir.join("Game.app"));
    let player = app.join("Contents/MacOS/Game");
    assert!(player.is_file(), "the player is in the bundle");
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).expect("plist");
    assert!(plist.contains("<key>CFBundleExecutable</key>\n  <string>Game</string>"));
    assert!(plist.contains("<key>CFBundlePackageType</key>\n  <string>APPL</string>"));
    assert!(!plist.contains("CFBundleIconFile"), "no game, no icon");
    let _ = std::fs::remove_dir_all(&outdir);
}

/// A title is escaped for the plist, and the identifier keeps only safe characters.
#[test]
fn a_title_is_escaped_and_the_identifier_is_safe() {
    let text = info("Game", None, Some("Game.icns"));
    assert!(text.contains("com.psxrs.Game"));
    assert!(text.contains("<key>CFBundleIconFile</key>\n  <string>Game.icns</string>"));
    assert!(text.contains("<key>NSHighResolutionCapable</key>\n  <true/>"));
    assert_eq!(
        super::escape("A & <B> \"C\""),
        "A &amp; &lt;B&gt; &quot;C&quot;"
    );
}
