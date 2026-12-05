//! The command line's flags with their exit codes, against a temporary library and data folder and
//! the fake engine.

mod common;

use common::*;
use serde_json::json;

#[test]
fn help_version_and_bad_flags() {
    let (_t, dir) = tmp();
    let o = psxrs(&dir, &["--version"]);
    assert!(
        o.status.success() && text(&o).contains("psxrs"),
        "{}",
        text(&o)
    );
    assert!(text(&o).contains(env!("CARGO_PKG_VERSION")));
    let help = psxrs(&dir, &["--help"]);
    assert!(help.status.success() && !text(&help).contains("nxrs"));
    assert_eq!(psxrs(&dir, &["--no-such-flag"]).status.code(), Some(2));
    // --smoke-build needs --build-output and --library
    assert_eq!(
        psxrs(&dir, &["--smoke-build", "x.pkg"]).status.code(),
        Some(2)
    );
}

#[test]
fn smoke_build_saves_a_ready_entry() {
    let (_t, dir) = tmp();
    let source = format!("{dir}/Test game [v0] & input");
    write(&format!("{source}/eboot.bin"), b"\x7FELF");
    write(&format!("{source}/sce_sys/param.sfo"), b"\0PSF");
    write(&format!("{source}.png"), &png());
    let (lib, output) = (
        format!("{dir}/library.json"),
        format!("{dir}/Build output [test]"),
    );
    write(
        &lib,
        json!({"schema": 1, "games": [], "psxrsBuild": FAKE})
            .to_string()
            .as_bytes(),
    );
    let args = [
        "--library",
        &lib,
        "--smoke-build",
        &source,
        "--build-output",
        &output,
    ];
    let o = psxrs(&dir, &args);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let saved = library(&lib);
    let game = &saved["games"][0];
    assert_eq!(game["buildIncomplete"], false);
    assert_eq!(game["builtSource"], game["source"]);
    // the card psxrs-build's info gave (the fake: the folder's name, its title ID)
    assert_eq!(game["titleId"], "CUSA00001");
    let base = format!("{output}/{}", game["outputName"].as_str().unwrap());
    assert!(std::path::Path::new(&format!("{base}{}", std::env::consts::EXE_SUFFIX)).is_file());
    assert!(std::path::Path::new(&format!("{base}_data/manifest.json")).is_file());
    // a source that is not one
    let bad = format!("{dir}/notes.txt");
    write(&bad, b"hello");
    let args = [
        "--library",
        &lib,
        "--smoke-build",
        &bad,
        "--build-output",
        &output,
    ];
    assert_eq!(psxrs(&dir, &args).status.code(), Some(2));
}

/// Needs a display: the window opens over a library, takes its picture and exits, leaving the
/// library as it was.
#[test]
fn the_window_opens_and_takes_its_picture() {
    let (_t, dir) = tmp();
    let lib = fixture(&dir);
    let before = library(&lib);
    let shot = format!("{dir}/preview.png");
    let args = [
        "--library",
        &lib,
        "--screenshot",
        &shot,
        "--screenshot-delay",
        "300",
    ];
    let o = psxrs(&dir, &args);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let saved = library(&lib);
    for (key, value) in before["games"][0].as_object().unwrap() {
        assert_eq!(&saved["games"][0][key], value, "{key}");
    }
    let picture = image::open(&shot).unwrap();
    assert!(picture.width() <= 1600 && picture.width() > 600);
}
