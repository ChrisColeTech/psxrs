//! The MIMG opcodes with a rule. A sample opcode is `image_sample` plus a bit field: the low
//! three bits say where the mip level comes from, then one bit for a depth compare and one
//! for a packed texel offset.

use crate::constants::opcodes::mimg;

const LEVEL_MASK: u16 = 0b111;
const COMPARE_BIT: u16 = 1 << 3;
const OFFSET_BIT: u16 = 1 << 4;
const FORMS: u16 = 1 << 5;

/// Where a sample's mip level comes from. The forms that also clamp the level (`_cl`) have
/// no rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LevelSource {
    Implicit,
    Gradient,
    Lod,
    Bias,
    Zero,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SampleForm {
    pub level: LevelSource,
    pub compare: bool,
    pub offset: bool,
}

impl SampleForm {
    /// How many address registers come before the coordinates of a 2D, array or cube
    /// sample: offset, bias, reference, and two derivatives each way.
    pub(super) fn before_coordinates(self) -> u8 {
        let level = match self.level {
            LevelSource::Bias => 1,
            LevelSource::Gradient => 4,
            _ => 0,
        };
        u8::from(self.offset) + u8::from(self.compare) + level
    }
}

pub(super) fn sample_form(opcode: u16) -> Option<SampleForm> {
    let field = opcode
        .checked_sub(mimg::IMAGE_SAMPLE)
        .filter(|f| *f < FORMS)?;
    let level = match field & LEVEL_MASK {
        0 => LevelSource::Implicit,
        2 => LevelSource::Gradient,
        4 => LevelSource::Lod,
        5 => LevelSource::Bias,
        7 => LevelSource::Zero,
        _ => return None,
    };
    Some(SampleForm {
        level,
        compare: field & COMPARE_BIT != 0,
        offset: field & OFFSET_BIT != 0,
    })
}

/// `image_load` and `image_load_mip`: whether the address ends with a mip level.
pub(super) fn load_has_level(opcode: u16) -> Option<bool> {
    match opcode {
        mimg::IMAGE_LOAD => Some(false),
        mimg::IMAGE_LOAD_MIP => Some(true),
        _ => None,
    }
}

pub(super) fn has_translation(opcode: u16) -> bool {
    sample_form(opcode).is_some()
        || load_has_level(opcode).is_some()
        || opcode == mimg::IMAGE_GET_RESINFO
}
