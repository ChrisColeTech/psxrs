use super::{FrontHost, Key};

/// Delivers one translated window key and applies P1's close behavior.
pub fn key(host: &mut dyn FrontHost, key: Key) {
    host.key_down(key);
    if matches!(key, Key::Escape | Key::Close) {
        host.quit_requested();
    }
}
