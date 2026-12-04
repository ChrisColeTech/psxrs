//! Scripted sticks and part-pressed triggers. The sticks' words are nxrs's: `LUp`, `RLeft` and so
//! on push a stick all the way, and `L<x>/<y>` and `R<x>/<y>` part way (-1 to 1, y up).
//! `L2:<n>` and `R2:<n>` pull a trigger part way (above 0, up to 1); nxrs has no such word.

use crate::formats::xinput::{Gamepad, exact_axes as axes};
use crate::model::Axes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    L2,
    R2,
}

impl Axis {
    pub const fn name(self) -> &'static str {
        match self {
            Self::LeftX => "left stick x",
            Self::LeftY => "left stick y",
            Self::RightX => "right stick x",
            Self::RightY => "right stick y",
            Self::L2 => "L2 pull",
            Self::R2 => "R2 pull",
        }
    }

    fn part(self, axes: &mut Axes) -> &mut u8 {
        match self {
            Self::LeftX => &mut axes.left.0,
            Self::LeftY => &mut axes.left.1,
            Self::RightX => &mut axes.right.0,
            Self::RightY => &mut axes.right.1,
            Self::L2 => &mut axes.l2,
            Self::R2 => &mut axes.r2,
        }
    }
}

/// An axis word whose number is missing or out of range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadAxis;

/// The axes a word sets, in the pad's bytes; None when it is not an axis word.
pub fn parse(word: &str) -> Result<Option<Vec<(Axis, u8)>>, BadAxis> {
    let word = word.to_ascii_lowercase();
    if let Some((name, pull)) = word.split_once(':') {
        let axis = match name {
            "l2" | "zl" => Axis::L2,
            "r2" | "zr" => Axis::R2,
            _ => return Ok(None),
        };
        let pull = (number(pull, 0.0)? * 255.0).round() as u8;
        // A pull of 0 beside the trigger's button would read as a full one.
        return match pull {
            0 => Err(BadAxis),
            pull => Ok(Some(vec![(axis, pull)])),
        };
    }
    let (across, down, rest) = if let Some(rest) = word.strip_prefix('l') {
        (Axis::LeftX, Axis::LeftY, rest)
    } else if let Some(rest) = word.strip_prefix('r') {
        (Axis::RightX, Axis::RightY, rest)
    } else {
        return Ok(None);
    };
    let one = |axis, x, y| Ok(Some(vec![(axis, stick(x, y, axis == across))]));
    match rest {
        "left" => return one(across, -1.0, 0.0),
        "right" => return one(across, 1.0, 0.0),
        "up" => return one(down, 0.0, 1.0),
        "down" => return one(down, 0.0, -1.0),
        _ => {}
    }
    let Some((x, y)) = rest.split_once('/') else {
        return Ok(None);
    };
    let (x, y) = (number(x, -1.0)?, number(y, -1.0)?);
    Ok(Some(vec![
        (across, stick(x, y, true)),
        (down, stick(x, y, false)),
    ]))
}

fn number(text: &str, least: f32) -> Result<f32, BadAxis> {
    let value = text.trim().parse::<f32>().map_err(|_| BadAxis)?;
    // false for a value that is not a number
    if (least..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err(BadAxis)
    }
}

/// One axis of a stick at `x`, `y`: an XInput stick's value there (nxrs's range and rounding),
/// as a real pad's becomes the pad's byte.
fn stick(x: f32, y: f32, across: bool) -> u8 {
    let reach = |value: f32| (value * 32_767.0).round() as i16;
    let left = axes(&Gamepad {
        left_x: reach(x),
        left_y: reach(y),
        ..Default::default()
    })
    .left;
    if across { left.0 } else { left.1 }
}

/// The axes a script holds. They replace a real pad's until they are released.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptedAxes {
    held: Vec<(Axis, u8)>,
}

impl ScriptedAxes {
    pub fn hold(&mut self, axes: &[(Axis, u8)]) {
        self.release(axes);
        self.held.extend_from_slice(axes);
    }

    /// Lets go of these axes, whatever value each was given.
    pub fn release(&mut self, axes: &[(Axis, u8)]) {
        let named = |axis: Axis| axes.iter().any(|(named, _)| *named == axis);
        self.held.retain(|(axis, _)| !named(*axis));
    }

    /// `real`, with the held axes in place of its own.
    pub fn over(&self, real: Axes) -> Axes {
        let mut axes = real;
        for (axis, value) in &self.held {
            *axis.part(&mut axes) = *value;
        }
        axes
    }
}
