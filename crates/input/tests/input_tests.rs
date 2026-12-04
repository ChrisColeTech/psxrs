use input::Button;
use input::formats::{keyboard, sony, xinput};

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
fn sticks_and_triggers_decode_per_report_layout() {
    let mut report = [0u8; 64];
    report[..7].copy_from_slice(&[1, 10, 20, 30, 40, 50, 60]);
    report[8] = 8;
    let dualsense = sony::decode(sony::DS5, sony::USB, &report).expect("DualSense report");
    let axes = dualsense.axes;
    assert_eq!((axes.left, axes.right), ((10, 20), (30, 40)));
    assert_eq!((axes.l2, axes.r2), (50, 60), "triggers before the buttons");
    report[5] = 8;
    report[8..10].copy_from_slice(&[70, 80]);
    let dualshock = sony::decode(sony::DS4, sony::USB, &report).expect("DualShock report");
    assert_eq!(
        (dualshock.axes.l2, dualshock.axes.r2),
        (70, 80),
        "after them"
    );

    let rest = xinput::axes(&xinput::Gamepad::default());
    assert_eq!(rest, input::Axes::default());
    let pushed = xinput::axes(&xinput::Gamepad {
        left_x: i16::MIN,
        left_y: i16::MAX,
        right_x: i16::MAX,
        right_y: i16::MIN,
        left_trigger: 255,
        right_trigger: 1,
        ..Default::default()
    });
    assert_eq!((pushed.left, pushed.right), ((0, 0), (255, 255)), "up is 0");
    assert_eq!((pushed.l2, pushed.r2), (255, 1));
}

#[test]
fn output_reports_carry_motors_and_light_and_are_signed_on_bluetooth() {
    use input::formats::sony_output::report;
    let output = input::Output {
        large_motor: 200,
        small_motor: 40,
        light_bar: Some([1, 2, 3]),
    };
    let usb = report(sony::DS5, sony::USB, 0, &output, true).expect("DualSense USB");
    assert_eq!((usb.len(), usb[0], usb[1], usb[2]), (48, 0x02, 0x03, 0x04));
    assert_eq!((usb[3], usb[4]), (40, 200), "small motor, then large");
    assert_eq!(&usb[45..48], &[1, 2, 3]);
    assert_eq!(usb[39], 0x04, "compatible vibration 2");
    let old = report(sony::DS5, sony::USB, 0, &output, false).expect("old firmware");
    assert_eq!(
        old[39], 0,
        "firmware before 2.21: no compatible vibration 2"
    );
    let quiet = input::Output::default();
    let release = report(sony::DS5, sony::USB, 0, &quiet, true).expect("DualSense release");
    assert_eq!(
        (release[2], release[39], release[42]),
        (0, 0x06, 0x02),
        "light handed back"
    );
    let wireless =
        report(sony::DS5, sony::BLUETOOTH, 3, &output, true).expect("DualSense Bluetooth");
    assert_eq!(
        (wireless.len(), wireless[0], wireless[1], wireless[2]),
        (78, 0x31, 0x30, 0x10)
    );
    let signature = u32::from_le_bytes(wireless[74..78].try_into().expect("crc"));
    assert_eq!(signature, sony::crc(0xa2, &wireless[..74]));
    let dualshock = report(sony::DS4, sony::USB, 0, &output, false).expect("DualShock USB");
    assert_eq!(
        (dualshock.len(), dualshock[0], dualshock[1]),
        (32, 0x05, 0x07)
    );
    assert_eq!(&dualshock[4..9], &[40, 200, 1, 2, 3]);
    let wireless =
        report(sony::DS4, sony::BLUETOOTH, 0, &quiet, false).expect("DualShock Bluetooth");
    assert_eq!(
        (wireless[0], wireless[1], wireless[3]),
        (0x11, 0xc4, 0x01),
        "motors only"
    );
    assert!(report(0, sony::USB, 0, &output, true).is_none());
}

/// nxrs's firmware gate: update 2.21 on (version word at byte 44), the Edge always, and a pad
/// whose firmware report is missing or short is taken to have it.
#[test]
fn compatible_vibration_follows_the_dualsense_firmware() {
    let mut firmware = vec![0u8; 64];
    firmware[0] = 0x20;
    firmware[44..46].copy_from_slice(&0x0214u16.to_le_bytes());
    assert!(!sony::vibration_v2(0x0ce6, Some(&firmware)));
    firmware[44..46].copy_from_slice(&0x0215u16.to_le_bytes());
    assert!(sony::vibration_v2(0x0ce6, Some(&firmware)));
    firmware[44..46].copy_from_slice(&0x0214u16.to_le_bytes());
    assert!(sony::vibration_v2(0x0df2, Some(&firmware)), "the Edge");
    assert!(sony::vibration_v2(0x0ce6, None));
    assert!(sony::vibration_v2(0x0ce6, Some(&firmware[..45])), "short");
}

/// nxrs's dead zone on both pad kinds: under 7000 of 32767 reads as the centre, at it does not.
#[test]
fn sticks_have_nxrs_dead_zone() {
    let at = |value: i16| {
        xinput::axes(&xinput::Gamepad {
            left_x: value,
            ..Default::default()
        })
    };
    assert_eq!(at(6_999).left.0, 128);
    assert_eq!(at(-6_999).left.0, 128);
    assert_eq!(at(7_000).left.0, ((7_000 + 32_768) >> 8) as u8);
    assert_eq!(at(-7_000).left.0, ((-7_000_i32 + 32_768) >> 8) as u8);
    let mut report = [0u8; 64];
    report[0] = 1;
    report[8] = 8;
    for (value, read) in [
        (101, 128),
        (155, 128),
        (100, 100),
        (156, 156),
        (0, 0),
        (255, 255),
    ] {
        report[1] = value;
        let state = sony::decode(sony::DS5, sony::USB, &report).expect("report");
        assert_eq!(state.axes.left.0, read, "{value}");
    }
}

#[test]
fn sony_models_and_transports_are_exact() {
    assert_eq!(sony::model(0x054c, 0x0ce6), sony::DS5);
    assert_eq!(sony::model(0x054c, 0x09cc), sony::DS4);
    assert_eq!(sony::transport(sony::DS5, 64, 48), sony::USB);
    assert_eq!(sony::transport(sony::DS4, 78, 78), sony::BLUETOOTH);
    assert_eq!(sony::crc(b'1', b"23456789"), 0xcbf4_3926);
}
