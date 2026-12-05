#![allow(clippy::expect_used)]

//! The display mode VideoOut tells a title of, from its `param.json` `attribute3`.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
mod video_out_fixture;

use video_out_fixture::{Fixture, fixture};

const OPEN: &str = "Up36PTk687E";
const OUTPUT: &str = "utPrVdxio-8";
const RESOLUTION: &str = "6kPnj51T62Y";

/// A title folder with this `param.json`, or none.
fn title(name: &str, json: Option<&str>) -> os::Vfs {
    let root = std::env::temp_dir().join(format!("psxrs-display-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sce_sys")).expect("folder");
    if let Some(json) = json {
        std::fs::write(root.join("sce_sys/param.json"), json).expect("param.json");
    }
    os::Vfs::new(root)
}

/// The output status's class and the resolution status's width and height.
fn told(f: &Fixture) -> (u64, u64) {
    assert_eq!(f.video(OUTPUT, vec![1, 0x1300]), 0);
    let class = f.word(0x1300) & 0xffff_ffff;
    assert_eq!(f.video(RESOLUTION, vec![1, 0x1300]), 0);
    (class, f.word(0x1300))
}

/// GTA VI's `attribute3` lacks bit 2: it is told of 2160p, the mode its composites are built
/// for (told of 1080p, it drew its scene into the top-left quarter).
#[test]
fn a_title_that_does_not_detect_the_resolution_is_told_of_2160p() {
    let f = fixture();
    assert_eq!(f.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    assert_eq!(told(&f), (1, 1920 | 1080 << 32), "before the title is read");
    let gta = title(
        "gta",
        Some(r#"{"titleId": "PPSA38500", "attribute3": 171966544}"#),
    );
    assert_eq!(
        f.video.take_title_display(&gta).expect("read"),
        (3840, 2160)
    );
    assert_eq!(told(&f), (2, 3840 | 2160 << 32));
    let none = title("none", Some(r#"{"titleId": "PPSA00001"}"#));
    assert_eq!(
        f.video.take_title_display(&none).expect("read"),
        (3840, 2160)
    );
}

/// A title with bit 2, and one with no `param.json` (a PS4 title), keeps 1920 x 1080.
#[test]
fn a_title_that_detects_it_or_has_no_param_json_keeps_1080p() {
    let f = fixture();
    assert_eq!(f.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    let detects = title("detects", Some(r#"{"attribute3": 20}"#));
    assert_eq!(
        f.video.take_title_display(&detects).expect("read"),
        (1920, 1080)
    );
    assert_eq!(told(&f), (1, 1920 | 1080 << 32));
    let ps4 = title("ps4", None);
    assert_eq!(
        f.video.take_title_display(&ps4).expect("read"),
        (1920, 1080)
    );
    let bad = title("bad", Some(r#"{"attribute3": "4"}"#));
    let error = f.video.take_title_display(&bad).expect_err("a string");
    assert!(error.to_string().contains("attribute3"), "{error}");
}
