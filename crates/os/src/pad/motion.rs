//! The pad's motion data as `ScePadData` carries it: acceleration (G), angular velocity
//! (radians a second) and the orientation quaternion. reference-matched: shadPS4Plus
//! `pad/pad.cpp:324-351` (the sensors as the host gives them, the orientation integrated from
//! the angular velocity between reads) and `input/controller.cpp:170-203`
//! (`CalculateOrientation`: q += ½ q⊗(ω, 0) dt, then normalised). The axes are the pad's own.

use super::PadInput;

/// A pad lying still and unturned: no reading yet.
const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

impl PadInput {
    /// A reading of the pad's sensors: acceleration in G, angular velocity in radians a second.
    pub fn set_motion(&self, acceleration: [f32; 3], angular_velocity: [f32; 3]) {
        let now = crate::startup_process_time::process_micros();
        self.change(|shared| {
            let since = shared.motion_at.map_or(0, |at| now.saturating_sub(at));
            shared.motion_at = Some(now);
            let seconds = since as f32 / 1e6;
            let motion = &mut shared.now.motion;
            motion.read(acceleration, angular_velocity, seconds);
        });
    }

    /// `scePadResetOrientation`: the pad's present attitude is the unturned one from now on.
    pub(crate) fn reset_orientation(&self) {
        self.change(|shared| shared.now.motion.reset_orientation());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadMotion {
    pub acceleration: [f32; 3],
    pub angular_velocity: [f32; 3],
    /// x, y, z, w.
    pub orientation: [f32; 4],
}

impl Default for PadMotion {
    fn default() -> Self {
        Self {
            acceleration: [0.0; 3],
            angular_velocity: [0.0; 3],
            orientation: IDENTITY,
        }
    }
}

impl PadMotion {
    /// A new reading `seconds` after the last: the orientation turned by the angular velocity
    /// over that time.
    pub(crate) fn read(
        &mut self,
        acceleration: [f32; 3],
        angular_velocity: [f32; 3],
        seconds: f32,
    ) {
        self.acceleration = acceleration;
        self.angular_velocity = angular_velocity;
        self.orientation = turned(self.orientation, angular_velocity, seconds);
    }

    pub(crate) fn reset_orientation(&mut self) {
        self.orientation = IDENTITY;
    }
}

#[cfg(test)]
#[path = "tests/motion.rs"]
mod tests;

fn turned([x, y, z, w]: [f32; 4], [wx, wy, wz]: [f32; 3], seconds: f32) -> [f32; 4] {
    // q ⊗ (ω, 0)
    let product = [
        w * wx + y * wz - z * wy,
        w * wy + z * wx - x * wz,
        w * wz + x * wy - y * wx,
        -x * wx - y * wy - z * wz,
    ];
    let mut q = [x, y, z, w];
    for (part, change) in q.iter_mut().zip(product) {
        *part += 0.5 * change * seconds;
    }
    let norm = q.iter().map(|part| part * part).sum::<f32>().sqrt();
    if norm.is_finite() && norm > 0.0 {
        q.map(|part| part / norm)
    } else {
        IDENTITY
    }
}
