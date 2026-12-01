#![allow(clippy::expect_used)]

//! Which flips a frame dump writes, and what is in its pictures.

use super::{Flips, write};
use crate::model::{DisplayFormat, SurfaceShape};

/// Whatever the surface's alpha is, the picture is opaque, and its colours are unchanged. Every
/// dump is written by this function: flips of both consoles, and targets in progress.
#[test]
fn a_picture_is_opaque_with_its_colours_unchanged() {
    let folder = std::env::temp_dir().join(format!("psxrs-frame-dump-{}", std::process::id()));
    let rows = [
        [[1, 2, 3, 0], [4, 5, 6, 127], [9; 4]],
        [[7, 8, 9, 255], [0, 0, 0, 0], [9; 4]],
    ];
    for (format, wanted) in [
        (DisplayFormat::Rgba8Srgb, [[1, 2, 3], [4, 5, 6], [7, 8, 9]]),
        (DisplayFormat::Bgra8Srgb, [[3, 2, 1], [6, 5, 4], [9, 8, 7]]),
    ] {
        let (width, height, pitch) = (2, 2, 3);
        let shape = SurfaceShape {
            format,
            width,
            height,
            pitch,
        };
        let bytes = rows.as_flattened().as_flattened();
        write(&folder, "picture", &shape, bytes).expect("a picture");
        let file = std::fs::File::open(folder.join("picture.png")).expect("its file");
        let reader = png::Decoder::new(std::io::BufReader::new(file)).read_info();
        let mut reader = reader.expect("a header");
        let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut pixels).expect("pixels");
        assert_eq!(info.color_type, png::ColorType::Rgba);
        let expected = wanted.iter().chain([&[0; 3]]);
        let expected: Vec<[u8; 4]> = expected.map(|[r, g, b]| [*r, *g, *b, 255]).collect();
        assert_eq!(pixels.as_chunks::<4>().0, expected, "{format:?}");
    }
    std::fs::remove_dir_all(&folder).expect("removed");
}

fn written(setting: Option<&str>) -> Vec<u64> {
    let flips = Flips::new(setting).expect("a setting");
    (0..10_000).filter(|flip| flips.has(*flip)).collect()
}

#[test]
fn without_a_setting_the_first_eight_flips_are_written() {
    assert_eq!(written(None), (0..8).collect::<Vec<_>>());
}

#[test]
fn a_setting_names_the_first_flip_and_how_far_apart_they_are() {
    let spaced: Vec<u64> = (0..60).map(|number| 33 + number * 30).collect();
    assert_eq!(written(Some("33:30")), spaced);
    assert_eq!(written(Some("5:1")), (5..65).collect::<Vec<_>>());
    assert_eq!(written(Some("0:1")), (0..60).collect::<Vec<_>>());
}

#[test]
fn a_setting_that_cannot_be_read_is_an_error_with_its_text() {
    for setting in ["", "33", "33:0", ":30", "33:", "-1:30", "33:30:1", "a:b"] {
        let error = Flips::new(Some(setting)).expect_err(setting);
        let error = error.to_string();
        for part in ["PSXRS_X6_FRAME_DUMP_FLIPS", &format!("{setting:?}")] {
            assert!(error.contains(part), "{part}: {error}");
        }
    }
}
