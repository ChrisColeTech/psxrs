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
