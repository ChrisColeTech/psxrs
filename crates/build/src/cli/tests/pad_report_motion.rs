//! The motion sensors from a pad's full report to `ScePadData`'s orientation, acceleration
//! and angular velocity (bytes 12, 28 and 40), on the same path as `pad_report_cases.rs`.

use input::services::monitor::recorded::{Recorded, Report};

use super::Path;
use super::bytes::{Form, Held, report};

const FULL_FORMS: [Form; 4] = [
    Form::Ds5Usb,
    Form::Ds5Bluetooth,
    Form::Ds4Usb,
    Form::Ds4Bluetooth,
];

fn sony(form: Form, sensors: [i16; 6]) -> Report {
    let held = Held {
        sensors,
        ..Held::default()
    };
    let (model, transport, bytes) = report(form, &held);
    Report::Sony {
        model,
        transport,
        bytes,
    }
}

/// Ten floats from byte 12: orientation x, y, z, w; acceleration; angular velocity.
fn motion(data: &[u8]) -> [f32; 10] {
    std::array::from_fn(|index| {
        let at = 12 + 4 * index;
        f32::from_le_bytes(data[at..at + 4].try_into().expect("float"))
    })
}

/// Raw gyro 2048, -1024, 512 (2, -1 and 0.5 degrees a second at 1024 a degree) and raw
/// acceleration 0, 8192, -4096 (0, 1 and -0.5 G at 8192 a G), in the pad's own axes.
const SENSORS: [i16; 6] = [2048, -1024, 512, 0, 8192, -4096];

#[test]
fn every_full_report_form_carries_the_sensors_to_sce_pad_read() {
    let radians = std::f32::consts::PI / 180.0;
    let gyro = [2.0 * radians, -radians, 0.5 * radians];
    for form in FULL_FORMS {
        let mut path = Path::new();
        let still = motion(&path.newest());
        assert_eq!(
            still,
            [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            "{form:?}"
        );
        let reports = vec![sony(form, SENSORS), sony(form, SENSORS)];
        let mut pad = Recorded::new("pad", reports);
        path.poll(&mut pad);
        let first = motion(&path.newest());
        assert_eq!(
            &first[..4],
            &[0.0, 0.0, 0.0, 1.0],
            "no time has passed: {form:?}"
        );
        assert_eq!(&first[4..7], &[0.0, 1.0, -0.5], "{form:?}");
        for (read, wanted) in first[7..].iter().zip(gyro) {
            assert!(
                (read - wanted).abs() < 1e-7,
                "{form:?}: {read} for {wanted}"
            );
        }
        // A second reading after some time: turned about +x (and the others), still a unit
        // quaternion.
        std::thread::sleep(std::time::Duration::from_millis(20));
        path.poll(&mut pad);
        let turned = motion(&path.newest());
        assert!(
            turned[0] > 0.0 && turned[1] < 0.0 && turned[2] > 0.0,
            "{turned:?}"
        );
        let length: f32 = turned[..4].iter().map(|part| part * part).sum();
        assert!((length - 1.0).abs() < 1e-5, "{form:?}: |q|² {length}");
        path.reset_orientation();
        let reset = motion(&path.newest());
        assert_eq!(&reset[..4], &[0.0, 0.0, 0.0, 1.0], "{form:?}");
        assert_eq!(&reset[4..7], &[0.0, 1.0, -0.5], "the sensors stay");
    }
}

/// The short Bluetooth report has no sensors: the last reading stays, and buttons still work.
#[test]
fn a_short_report_leaves_the_last_reading() {
    let mut path = Path::new();
    let (model, transport, short) = report(Form::Ds5Short, &Held::default());
    let short = Report::Sony {
        model,
        transport,
        bytes: short,
    };
    let reports = vec![sony(Form::Ds5Bluetooth, SENSORS), short];
    let mut pad = Recorded::new("pad", reports);
    path.poll(&mut pad);
    path.poll(&mut pad);
    let read = motion(&path.newest());
    assert_eq!(&read[4..7], &[0.0, 1.0, -0.5]);
    let events = path.seen.iter();
    let readings = events.filter(|event| matches!(event, input::Event::Motion { .. }));
    assert_eq!(readings.count(), 1, "one reading, from the full report");
}
