use std::path::Path;

use super::player_root;

/// A player in `<name>.app/Contents/MacOS` plays the `<name>_data` beside the bundle.
#[test]
fn a_bundled_player_looks_beside_its_bundle() {
    let inside = Path::new("/games/FirstLight/FirstLight.app/Contents/MacOS");
    assert_eq!(player_root(inside), Path::new("/games/FirstLight"));
}

/// A player that is not in a bundle looks in its own folder.
#[test]
fn a_plain_player_looks_in_its_own_folder() {
    let folder = Path::new("/games/FirstLight");
    assert_eq!(player_root(folder), folder);
    let not_app = Path::new("/games/FirstLight/Thing/Contents/MacOS");
    assert_eq!(player_root(not_app), not_app);
}
