use super::{GAP, MARGIN, layout, shorten};

/// A text of `letters` in a 1208-pixel line, with letters half as wide as they are high.
fn height_of(letters: i32) -> impl Fn(i32) -> i32 {
    move |font| (letters * font / 2 / 1208 + 1) * font * 4 / 3
}

#[test]
fn a_short_text_is_as_large_as_the_screens_scale_asks_and_the_icon_keeps_its_size() {
    let placed = layout(720, 256, 96, height_of(40));
    assert_eq!((placed.font, placed.icon), (20, 256));
    let placed = layout(2160, 512, 288, height_of(40));
    assert_eq!((placed.font, placed.icon), (60, 512));
    assert_eq!(placed.text_top, placed.icon_top + 512 + GAP);
}

#[test]
fn a_long_text_is_made_smaller_and_shares_the_window_with_the_icon() {
    for letters in [200, 500, 1000, 2000] {
        let measure = height_of(letters);
        let placed = layout(720, 512, 288, &measure);
        assert!((14..=60).contains(&placed.font), "{letters}: {placed:?}");
        assert!(placed.icon >= 180, "{letters}: {placed:?}");
        let bottom = placed.text_top + measure(placed.font);
        assert!(placed.icon_top >= MARGIN && bottom <= 720 - MARGIN + 1);
    }
}

#[test]
fn a_text_that_leaves_no_room_hides_the_icon() {
    let placed = layout(720, 512, 96, height_of(4500));
    assert_eq!(placed.icon, 0, "{placed:?}");
    assert_eq!(placed.text_top, placed.icon_top);
    let placed = layout(40, 512, 96, height_of(4500));
    assert_eq!((placed.font, placed.icon), (14, 0), "a tiny window");
    assert!(placed.text_top >= 0);
}

#[test]
fn a_text_too_long_at_any_size_keeps_its_end_which_names_the_log() {
    let log = "The run's output is in D:\\a folder\\lift-run.log.";
    let text = "Stopped: ".to_owned() + &"é refused ".repeat(1000) + log;
    let short = shorten(&text, |text| text.chars().count() <= 2000);
    assert!(short.starts_with("Stopped: é refused"));
    assert!(short.contains(" [...] ") && short.ends_with(log));
    assert!((1000..=2000).contains(&short.chars().count()));
    let end = shorten(&text, |_| false);
    assert!(end.ends_with(log) && end.chars().count() == 400);
    assert_eq!(shorten("fits", |_| true), "fits");
}
