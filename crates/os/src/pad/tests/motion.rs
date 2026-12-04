use std::f32::consts::{FRAC_1_SQRT_2, PI};

use super::PadMotion;

fn close(found: [f32; 4], wanted: [f32; 4]) -> bool {
    found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-3)
}

/// Half a turn a second about z, read a thousand times over a second: half a turn, the
/// quaternion (0, 0, 1, 0); a quarter turn about x over half a second at the same rate.
#[test]
fn readings_turn_the_orientation_by_the_angular_velocity() {
    let mut motion = PadMotion::default();
    for _ in 0..1000 {
        motion.read([0.0, 0.0, -1.0], [0.0, 0.0, PI], 0.001);
    }
    assert!(
        close(motion.orientation, [0.0, 0.0, 1.0, 0.0]),
        "{:?}",
        motion.orientation
    );
    assert_eq!(motion.acceleration, [0.0, 0.0, -1.0]);
    motion.reset_orientation();
    assert_eq!(motion.orientation, [0.0, 0.0, 0.0, 1.0]);
    for _ in 0..500 {
        motion.read([0.0; 3], [PI, 0.0, 0.0], 0.001);
    }
    let quarter = [FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2];
    assert!(
        close(motion.orientation, quarter),
        "{:?}",
        motion.orientation
    );
}

/// No time, no turn; a reading that would make the quaternion non-finite starts it again from
/// the identity rather than leaving a NaN orientation (the sensors themselves are 16-bit
/// integers scaled, so always finite).
#[test]
fn no_time_is_no_turn_and_the_orientation_stays_finite() {
    let mut motion = PadMotion::default();
    motion.read([0.0; 3], [5.0, 5.0, 5.0], 0.0);
    assert_eq!(motion.orientation, [0.0, 0.0, 0.0, 1.0]);
    motion.read([0.0; 3], [f32::NAN, 0.0, 0.0], 0.01);
    assert_eq!(motion.orientation, [0.0, 0.0, 0.0, 1.0]);
}
