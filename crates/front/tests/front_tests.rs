use psxrs_front::model::{FrontHost, Key, events};

#[derive(Default)]
struct Recorder {
    focused: Option<bool>,
    keys: Vec<Key>,
    quit: bool,
}

impl FrontHost for Recorder {
    fn focus_changed(&mut self, focused: bool) {
        self.focused = Some(focused);
    }

    fn key_down(&mut self, key: Key) {
        self.keys.push(key);
    }

    fn quit_requested(&mut self) {
        self.quit = true;
    }
}

#[test]
fn host_receives_focus_keys_and_quit() {
    let mut host = Recorder::default();
    host.focus_changed(true);
    host.key_down(Key::Escape);
    host.key_down(Key::F11);
    host.quit_requested();
    assert_eq!(host.focused, Option::Some(true));
    assert_eq!(host.keys, vec![Key::Escape, Key::F11]);
    assert!(host.quit);
}

#[test]
fn key_variants_are_distinct() {
    assert_ne!(Key::Escape, Key::F11);
    assert_ne!(Key::F11, Key::AltEnter);
    assert_ne!(Key::AltEnter, Key::Close);
}

#[test]
fn title_and_icon_are_prepared_for_the_window() {
    assert_eq!(
        psxrs_front::window_title("Grand Theft Auto VI"),
        "Grand Theft Auto VI - psxrs"
    );
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer
            .write_image_data(&[255, 0, 0, 255, 0, 255, 0, 128])
            .expect("pixels");
    }
    assert_eq!(psxrs_front::icon_size(&png).expect("decode"), (2, 1));
    assert!(psxrs_front::icon_size(b"not png").is_err());
}

#[test]
fn translated_close_keys_notify_the_host() {
    let mut host = Recorder::default();
    events::key(&mut host, Key::F11);
    assert_eq!(host.keys, vec![Key::F11]);
    assert!(!host.quit);
    events::key(&mut host, Key::Escape);
    assert_eq!(host.keys, vec![Key::F11, Key::Escape]);
    assert!(host.quit);
}
