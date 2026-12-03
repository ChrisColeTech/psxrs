use os::{PadButton, STICK_CENTRE};

use super::PadRoute;
use crate::cli::show::pad_view::PadView;

#[test]
fn window_input_becomes_the_guests_pad_state() {
    let route = PadRoute::default();
    let pad = route.pad();
    assert!(pad.sample().connected, "the keyboard is always a device");
    route.button(input::Button::Cross, true);
    route.button(input::Button::Up, true);
    route.button(input::Button::Create, true);
    route.button(input::Button::Ps, true);
    let cross_up = PadButton::Cross as u32 | PadButton::Up as u32;
    assert_eq!(pad.sample().buttons, cross_up, "Create and PS stay out");
    route.button(input::Button::Cross, false);
    assert_eq!(pad.sample().buttons, PadButton::Up as u32);

    route.axes(input::Axes {
        left: (0, 255),
        right: (STICK_CENTRE, 3),
        l2: 9,
        r2: 200,
    });
    let axes = pad.sample().axes;
    assert_eq!(
        (axes.left, axes.right, axes.l2, axes.r2),
        ((0, 255), (128, 3), 9, 200)
    );

    route.touch(640, 360, true);
    assert_eq!(
        pad.sample().touch,
        Some((1, 960, 475)),
        "the centre stays the centre"
    );
    route.touch(5000, 5000, true);
    assert_eq!(
        pad.sample().touch,
        Some((1, 1918, 948)),
        "clamped to the pad's edge"
    );
    route.touch(0, 0, false);
    assert_eq!(pad.sample().touch, None);
    route.touch(0, 0, true);
    assert_eq!(
        pad.sample().touch,
        Some((2, 0, 0)),
        "a new touch has a new id"
    );
}

/// The control pipe's words, as far as what `scePadReadState` writes: nothing between changes a
/// value near the centre (no dead zone) or rounds it again.
#[test]
fn scripted_sticks_and_triggers_are_what_a_title_reads() {
    let route = PadRoute::default();
    let view = PadView::open(&route).expect("pad view");
    let mut held = input::formats::scripted::ScriptedAxes::default();
    let mut read = |words: &[&str], buttons: &str, wanted: &str| {
        held = Default::default();
        for word in words {
            let axes = input::formats::scripted::parse(word).expect("in range");
            held.hold(&axes.expect("an axis word"));
        }
        route.axes(held.over(input::Axes::default()));
        let line = format!("Pad as a title reads it: buttons {buttons}, {wanted}, touch none");
        assert_eq!(view.line(), line, "{words:?}");
    };
    let none = "0x00000000";
    let rest = "left stick 128,128, right stick 128,128, L2 0, R2 0";
    read(&[], none, rest);
    read(&["L0/0", "R0/0"], none, rest);
    let part = "left stick 129,126, right stick 64,192, L2 1, R2 128";
    let words = ["L0.01/0.01", "R-0.5/-0.5", "L2:0.004", "R2:0.5"];
    read(&words, none, part);
    let full = "left stick 0,0, right stick 255,255, L2 255, R2 255";
    read(&["L-1/1", "RRight", "RDown", "L2:1", "R2:1"], none, full);

    route.button(input::Button::Cross, true);
    route.button(input::Button::L2, true);
    let with_buttons = "left stick 128,0, right stick 128,128, L2 128, R2 0";
    read(&["LUp", "L2:0.5"], "0x00004100", with_buttons);
    let button_alone = "left stick 128,128, right stick 128,128, L2 255, R2 0";
    read(&[], "0x00004100", button_alone);
    route.button(input::Button::Cross, false);
    route.button(input::Button::L2, false);
    read(&[], none, rest);
}

/// The shell's line is `scePadReadState`'s own output, through the registry.
#[test]
fn the_shells_pad_line_is_what_read_state_wrote() {
    let route = PadRoute::default();
    let view = PadView::open(&route).expect("pad view");
    assert_eq!(
        view.line(),
        "Pad as a title reads it: buttons 0x00000000, left stick 128,128, right stick \
         128,128, L2 0, R2 0, touch none"
    );
    route.button(input::Button::Cross, true);
    route.button(input::Button::R2, true);
    route.touch(320, 180, true);
    assert_eq!(
        view.line(),
        "Pad as a title reads it: buttons 0x00004200, left stick 128,128, right stick \
         128,128, L2 0, R2 255, touch 480,237"
    );
    assert_eq!(
        route.output(),
        input::Output::default(),
        "nothing asked of the pads"
    );
}

#[test]
fn keyboard_sticks_reach_real_guest_pad_queries_and_clear() {
    let route = PadRoute::default();
    let view = PadView::open(&route).expect("pad registry");
    let mut keyboard = input::formats::keyboard::Keyboard::default();
    keyboard.key(b'W' as u32, true);
    keyboard.key(b'D' as u32, true);
    keyboard.key(b'I' as u32, true);
    let state = keyboard.key(b'J' as u32, true);
    route.axes(state.axes);
    assert!(view.line().contains("left stick 255,0, right stick 0,0"));
    keyboard.key(b'S' as u32, true);
    route.axes(keyboard.key(b'L' as u32, true).axes);
    assert!(
        view.line()
            .contains("left stick 255,128, right stick 128,0")
    );
    keyboard.clear();
    route.axes(keyboard.key(b'J' as u32, false).axes);
    assert!(
        view.line()
            .contains("left stick 128,128, right stick 128,128")
    );
}
