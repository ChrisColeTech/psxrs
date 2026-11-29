use psxrs_front::model::{FrontHost, Key};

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
