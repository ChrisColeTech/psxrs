//! `motion <ax> <ay> <az> <wx> <wy> <wz>`: one reading of the pad's motion sensors, as a pad
//! with sensors sends it (`input::Motion`: acceleration in G, gravity included, and turn rate in
//! radians a second, in the pad's own frame). The pad integrates its orientation from the turn
//! rate between readings (`os/pad/motion.rs`), so a test run turns the pad by sending a still
//! reading, then the same turning reading at short steps, then a still one at the new attitude.

use crate::constants::control::{self as words, MOST_G, MOST_TURN};
use crate::model::control::Command;

pub fn motion(arguments: &str) -> Result<Command, String> {
    let values = arguments
        .split_whitespace()
        .map(|value| value.parse::<f32>().ok().filter(|value| value.is_finite()))
        .collect::<Option<Vec<f32>>>();
    let Some([ax, ay, az, wx, wy, wz]) =
        values.and_then(|values| <[f32; 6]>::try_from(values).ok())
    else {
        return Err(words::BAD_MOTION.to_string());
    };
    let g = |value: f32| value.clamp(-MOST_G, MOST_G);
    let turn = |value: f32| value.clamp(-MOST_TURN, MOST_TURN);
    Ok(Command::Motion(input::Motion {
        acceleration: [g(ax), g(ay), g(az)],
        angular_velocity: [turn(wx), turn(wy), turn(wz)],
    }))
}

/// What a reading's reply says: the values the pad was given, after the ranges.
pub fn reply(motion: &input::Motion) -> String {
    let [ax, ay, az] = motion.acceleration;
    let [wx, wy, wz] = motion.angular_velocity;
    format!("motion {ax} {ay} {az} {wx} {wy} {wz}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_takes_six_finite_values_within_the_sensors_ranges() {
        let Ok(Command::Motion(reading)) = motion("1 0 0 0 0 99") else {
            panic!("motion")
        };
        assert_eq!(reading.acceleration, [1.0, 0.0, 0.0]);
        assert_eq!(reading.angular_velocity, [0.0, 0.0, MOST_TURN]);
        assert_eq!(reply(&reading), "motion 1 0 0 0 0 35\n");
        assert!(motion("1 0 0 0 0").is_err());
        assert!(motion("1 0 0 0 0 0 0").is_err());
        assert!(motion("1 0 nan 0 0 0").is_err());
    }
}
