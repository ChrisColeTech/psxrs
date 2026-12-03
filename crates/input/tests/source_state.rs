use input::constants::{CONTROL, KEYBOARD};
use input::formats::keyboard::Keyboard;
use input::model::source_state::Sources;
use input::{Axes, Button};

#[test]
fn keyboard_aliases_and_opposite_sticks_release_independently() {
    let mut keys = Keyboard::default();
    keys.key(b'X' as u32, true);
    keys.key(b' ' as u32, true);
    assert!(
        keys.key(b'X' as u32, false)
            .buttons
            .contains(&Button::Cross)
    );
    assert!(keys.key(b' ' as u32, false).buttons.is_empty());
    assert_eq!(keys.key(b'W' as u32, true).axes.left, (128, 0));
    assert_eq!(keys.key(b'S' as u32, true).axes.left, (128, 128));
    assert_eq!(keys.key(b'W' as u32, false).axes.left, (128, 255));
    assert_eq!(keys.key(b'J' as u32, true).axes.right, (0, 128));
    assert_eq!(keys.key(b'L' as u32, true).axes.right, (128, 128));
    keys.clear();
    assert_eq!(keys.key(b'L' as u32, false).axes, Axes::default());
}

#[test]
fn focus_loss_and_modal_release_never_clear_control_or_other_sources() {
    let mut sources = Sources::new(true);
    sources.button(KEYBOARD, Button::Cross, true);
    sources.button(CONTROL, Button::Cross, true);
    sources.button("pad-a", Button::Square, true);
    sources.button("pad-b", Button::Square, true);
    sources.remove("pad-a");
    assert!(sources.snapshot().buttons.contains(&Button::Square));
    sources.focused = false;
    sources.release_physical();
    assert_eq!(sources.snapshot().buttons, [Button::Cross].into());
    sources.button(KEYBOARD, Button::Square, true);
    assert_eq!(sources.snapshot().buttons, [Button::Cross].into());
    sources.modal = true;
    assert!(sources.snapshot().buttons.is_empty());
    sources.button(CONTROL, Button::Cross, false);
    sources.modal = false;
    sources.focused = true;
    assert!(sources.snapshot().buttons.is_empty());
}

#[test]
fn disconnect_and_release_restore_other_axes_without_sticking() {
    let mut sources = Sources::new(true);
    sources.axes(
        "pad",
        Axes {
            left: (180, 128),
            ..Axes::default()
        },
    );
    sources.axes(
        KEYBOARD,
        Axes {
            left: (255, 128),
            ..Axes::default()
        },
    );
    assert_eq!(sources.snapshot().axes.left.0, 255);
    sources.remove(KEYBOARD);
    assert_eq!(sources.snapshot().axes.left.0, 180);
    sources.remove("pad");
    assert_eq!(sources.snapshot().axes, Axes::default());
}
