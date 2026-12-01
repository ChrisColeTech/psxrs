use super::draw;
use crate::model::VideoFrame;
use crate::services::icon::Image;
use crate::services::platform::paint::{Content, picture};

const REASON: &str = "Stopped: lift guest stopped at gpu submit: a refusal that is long enough \
     to wrap. The run's output is in D:\\games\\a game\\lift-run.log.";

fn panel(width: i32, height: i32, dpi: u32, help: bool, reason: &str) -> VideoFrame {
    let image = Image {
        width: 8,
        height: 8,
        bgra: [0, 0, 255, 255].repeat(64),
    };
    let content = Content {
        image: &image,
        help,
        lines: ["CUSA00000", reason],
    };
    picture(width, height, dpi, &content).expect("a picture")
}

fn count(picture: &VideoFrame, wanted: impl Fn(&[u8; 4]) -> bool) -> usize {
    let texels = picture.bgra.as_chunks::<4>().0;
    texels.iter().filter(|texel| wanted(texel)).count()
}

fn dark(picture: &VideoFrame) -> usize {
    count(picture, |texel| texel[..3].iter().all(|part| *part < 100))
}

#[test]
fn a_picture_needs_an_area_and_is_opaque() {
    assert!(draw(0, 100, |_| {}).is_none());
    assert!(draw(100, -1, |_| {}).is_none());
    let empty = draw(3, 2, |_| {}).expect("a picture");
    assert_eq!((empty.width, empty.height), (3, 2));
    assert_eq!(empty.bgra, [0, 0, 0, 255].repeat(6));
}

#[test]
fn the_panel_is_drawn_at_each_windows_size_with_its_icon_and_text() {
    for (width, height, dpi) in [(1280, 720, 96), (1280, 720, 288), (3840, 2160, 288)] {
        let drawn = panel(width, height, dpi, false, REASON);
        assert_eq!((drawn.width, drawn.height), (width as u32, height as u32));
        assert_eq!(drawn.bgra.len(), (width * height * 4) as usize);
        assert_eq!(drawn.bgra[..4], [255; 4], "white");
        assert!(count(&drawn, |texel| *texel == [0, 0, 255, 255]) >= 16);
        assert!(dark(&drawn) > 500, "{width} x {height} at {dpi}");
        let more = dark(&panel(width, height, dpi, false, ""));
        assert!(dark(&drawn) > 2 * more, "the reason is drawn");
        assert_eq!(drawn, panel(width, height, dpi, false, REASON), "again");
    }
}

#[test]
fn text_is_larger_on_a_scaled_screen_and_the_help_is_drawn_too() {
    let (plain, scaled) = (
        panel(1920, 1080, 96, false, "Stopped"),
        panel(1920, 1080, 288, false, "Stopped"),
    );
    assert!(dark(&scaled) > 4 * dark(&plain));
    let help = panel(1280, 720, 96, true, REASON);
    assert_eq!(help.bgra[..4], [0xf5, 0xf5, 0xf5, 255]);
    assert!(dark(&help) > 500);
    panel(1, 1, 96, false, REASON);
    panel(200, 60, 288, false, &REASON.repeat(40));
}
