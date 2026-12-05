//! The command-line verbs with their exit codes: build, the source, the doctor, images.

mod common;

use common::*;

#[test]
fn build_verb_builds_the_selected_game() {
    let (_t, dir) = tmp();
    let lib = fixture(&dir);
    let data = format!("{dir}/data");
    let o = psxrs(
        &data,
        &["--library", &lib, "--select-title", "tetris", "--build"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let game = &library(&lib)["games"][0];
    assert!(game["lastBuilt"].as_str().is_some_and(|d| !d.is_empty()));
    assert_eq!(game["buildIncomplete"], false);
}

#[test]
fn source_can_be_changed_and_built_through_the_product_cli() {
    let (_t, dir) = tmp();
    let lib = fixture(&dir);
    let data = format!("{dir}/data");
    let source = package(&dir, "replacement");
    let args = [
        "--library",
        &lib,
        "--select-title",
        "Tetris",
        "--source",
        &source,
        "--build",
    ];
    let o = psxrs(&data, &args);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("Source:"));
    let game = &library(&lib)["games"][0];
    let normalized =
        |value: &serde_json::Value| value.as_str().unwrap().replace('\\', "/").to_lowercase();
    let want = source.replace('\\', "/").to_lowercase();
    assert_eq!(normalized(&game["source"]), want);
    assert_eq!(normalized(&game["builtSource"]), want);
    // a source psxrs-build cannot read is refused and nothing changes
    let bad = format!("{dir}/notes.pkg");
    write(&bad, b"hello");
    let args = [
        "--library",
        &lib,
        "--select-title",
        "Tetris",
        "--source",
        &bad,
    ];
    let o = psxrs(&data, &args);
    assert_eq!(o.status.code(), Some(1));
    assert!(
        text(&o).contains("not a PS4 or PS5 package"),
        "{}",
        text(&o)
    );
}

#[test]
fn doctor_and_images() {
    let (_t, dir) = tmp();
    let lib = fixture(&dir);
    let data = format!("{dir}/data");
    let o = psxrs(&data, &["--library", &lib, "--doctor"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("\u{2713} compiler (lift builds)"));
    let o = std::process::Command::new(PSXRS)
        .args(["--library", &lib, "--doctor"])
        .env("PSXRS_DATA_DIR", &data)
        .env("FAKE_DOCTOR_FAIL", "1")
        .env_remove("PSXRS_BUILD")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("\u{2717} free memory for compilers"));
    let png = format!("{dir}/one.png");
    let pixel = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
    pixel.save(&png).unwrap();
    assert_eq!(
        psxrs(&data, &["--check-image", &png]).status.code(),
        Some(0)
    );
    write(&format!("{dir}/bad.png"), b"not an image");
    let bad = format!("{dir}/bad.png");
    assert_eq!(
        psxrs(&data, &["--check-image", &bad]).status.code(),
        Some(1)
    );
}
