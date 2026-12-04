//! nxrs's `button_layout` / `button_map` table (its `layout.rs` tests, on PlayStation buttons)
//! and its rumble levels (`RumbleSettings` tests).

use input::Button;
use input::formats::layout::{SWITCH, XBOX, apply, build, describe};
use input::formats::rumble::Rumble;
use input::formats::sony::bit;

fn bits(buttons: &[Button]) -> u32 {
    buttons
        .iter()
        .fold(0, |all, button| all | 1 << bit(*button))
}

#[test]
fn layouts() {
    let (switch, bad, _) = build("switch", "");
    assert_eq!(bad, 0);
    for button in input::formats::sony::BUTTONS {
        assert_eq!(apply(&switch, bits(&[button])), bits(&[button]), "{button}");
    }
    let (xbox, _, _) = build("xbox", "");
    assert_eq!(xbox.layout, XBOX);
    let by_label = [
        (Button::Cross, Button::Circle),
        (Button::Circle, Button::Cross),
        (Button::Square, Button::Triangle),
        (Button::Triangle, Button::Square),
        (Button::L1, Button::L1),
    ];
    for (pressed, read) in by_label {
        assert_eq!(apply(&xbox, bits(&[pressed])), bits(&[read]), "{pressed}");
    }
    assert_eq!(
        describe(&switch),
        "switch (Circle=right Cross=bottom Triangle=top Square=left)"
    );
    assert_eq!(
        describe(&xbox),
        "xbox (Circle=bottom Cross=right Triangle=left Square=top)"
    );
}

#[test]
fn overrides_and_errors() {
    let (map, bad, _) = build("switch", "South:A east:b; zl:zr,zr:zl l:none");
    assert_eq!(bad, 0);
    assert_eq!(apply(&map, bits(&[Button::Cross])), bits(&[Button::Circle]));
    assert_eq!(apply(&map, bits(&[Button::L2])), bits(&[Button::R2]));
    assert_eq!(apply(&map, bits(&[Button::L1])), 0, "mapped to none");
    let system = bits(&[Button::Ps, Button::Touchpad]);
    assert_eq!(apply(&map, system), system, "not positions: they pass");
    assert!(describe(&map).contains("button_map: east:b south:a l:none zl:zr zr:zl"));
    let (map, bad, error) = build("gamecube", "south:q nonsense cross:b");
    assert_eq!(bad, 3);
    assert!(error.contains("gamecube"));
    assert_eq!(map.layout, SWITCH);
    assert_eq!(apply(&map, bits(&[Button::Cross])), bits(&[Button::Cross]));
    let both = bits(&[Button::Cross, Button::Circle]);
    let (swap, _, _) = build("switch", "south:a east:b");
    assert_eq!(apply(&swap, both), both, "a swap keeps both held");
}

/// nxrs's `rumble_settings_as_nxnative`: off is silent, the gain scales and caps, the cutoff
/// silences and stretches.
#[test]
fn rumble_settings_as_nxrs() {
    let plain = Rumble::default();
    assert_eq!(plain.level(0.5), 0.5);
    let off = Rumble { on: false, ..plain };
    assert_eq!(off.level(1.0), 0.0);
    let gain = Rumble { gain: 2.0, ..plain };
    assert_eq!((gain.level(0.25), gain.level(0.75)), (0.5, 1.0));
    let cutoff = Rumble { min: 0.45, ..plain };
    assert_eq!(cutoff.level(0.45), 0.0);
    assert!((cutoff.level(0.725) - 0.5).abs() < 1e-6);
    assert_eq!(plain.level(f32::NAN), 0.0);
    let output = input::Output {
        large_motor: 255,
        small_motor: 51,
        light_bar: Some([1, 2, 3]),
    };
    let half = Rumble { gain: 0.5, ..plain }.apply(output);
    assert_eq!((half.large_motor, half.small_motor), (128, 26));
    assert_eq!(half.light_bar, Some([1, 2, 3]), "the light is not rumble");
    assert_eq!(off.apply(output).large_motor, 0);
}
