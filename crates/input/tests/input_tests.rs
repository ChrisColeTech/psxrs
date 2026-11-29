use psxrs_input::Button;
use psxrs_input::formats::{keyboard, sony, xinput};

#[test]
fn command_and_keyboard_names_extend_the_existing_grammar() {
    assert_eq!(Button::parse("A"), Some(Button::Cross));
    assert_eq!(Button::parse("Cross"), Some(Button::Cross));
    assert_eq!(Button::parse("Plus"), Some(Button::Options));
    assert_eq!(keyboard::button(0x58), Some(Button::Cross));
    assert_eq!(keyboard::button(0x25), Some(Button::Left));
}

#[test]
fn xinput_buttons_map_to_playstation_positions() {
    let pad = xinput::Gamepad {
        buttons: 0x1000 | 0x0001,
        left_trigger: 100,
        ..Default::default()
    };
    let buttons = xinput::buttons(&pad);
    let changed: Vec<_> = xinput::changes(0, buttons).collect();
    assert!(changed.contains(&(Button::Cross, true)));
    assert!(changed.contains(&(Button::Up, true)));
    assert!(changed.contains(&(Button::L2, true)));
}

#[test]
fn dualsense_usb_report_decodes_face_options_and_hat() {
    let mut report = [0u8; 64];
    report[0] = 1;
    report[8] = 0x20 | 1;
    report[9] = 0x20;
    let state = sony::decode(sony::DS5, sony::USB, &report).expect("DualSense report");
    let changed: Vec<_> = xinput::changes(0, state.buttons).collect();
    assert!(changed.contains(&(Button::Cross, true)));
    assert!(changed.contains(&(Button::Options, true)));
    assert!(changed.contains(&(Button::Up, true)));
    assert!(changed.contains(&(Button::Right, true)));
}

#[test]
fn sony_models_and_transports_are_exact() {
    assert_eq!(sony::model(0x054c, 0x0ce6), sony::DS5);
    assert_eq!(sony::model(0x054c, 0x09cc), sony::DS4);
    assert_eq!(sony::transport(sony::DS5, 64, 48), sony::USB);
    assert_eq!(sony::transport(sony::DS4, 78, 78), sony::BLUETOOTH);
    assert_eq!(sony::crc(b'1', b"23456789"), 0xcbf4_3926);
}
