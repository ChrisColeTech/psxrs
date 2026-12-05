//! What a MIMG opcode does, by its number. gfx7 and gfx10 number these alike (llvm-mc
//! `-mcpu=gfx1013` assembles every gfx10 form to gfx7's number). A sample opcode is
//! `image_sample` (0x20) plus a bit field: the low three bits say where the mip level comes
//! from, then one bit for a depth compare and one for a packed texel offset. A gather is the
//! same field from `image_gather4` (0x40).

const SAMPLE: u16 = 0x20;
const GATHER: u16 = 0x40;
const LEVEL_MASK: u16 = 0b111;
const COMPARE_BIT: u16 = 1 << 3;
const OFFSET_BIT: u16 = 1 << 4;
const FORMS: u16 = 1 << 5;

/// Where a sample's mip level comes from. The implicit, gradient and bias levels each have a
/// form that also clamps the level from below (`_cl`: field 1, 3 and 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LevelSource {
    Implicit,
    Gradient,
    Lod,
    Bias,
    Zero,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SampleForm {
    pub level: LevelSource,
    pub compare: bool,
    pub offset: bool,
    /// `_cl`: the smallest level to read is the last address.
    pub clamp: bool,
}

impl SampleForm {
    /// How many address registers come before the coordinates: offset, bias, reference,
    /// and `derivatives` derivatives each way.
    pub(crate) fn before_coordinates(self, derivatives: u8) -> u8 {
        let level = match self.level {
            LevelSource::Bias => 1,
            LevelSource::Gradient => 2 * derivatives,
            _ => 0,
        };
        u8::from(self.offset) + u8::from(self.compare) + level
    }

    /// How many address registers come after the coordinates: the level, or the clamp.
    pub(crate) fn after_coordinates(self) -> u8 {
        u8::from(self.level == LevelSource::Lod) + u8::from(self.clamp)
    }
}

fn form(opcode: u16, base: u16) -> Option<SampleForm> {
    let field = opcode.checked_sub(base).filter(|f| *f < FORMS)?;
    let (level, clamp) = match field & LEVEL_MASK {
        0 => (LevelSource::Implicit, false),
        1 => (LevelSource::Implicit, true),
        2 => (LevelSource::Gradient, false),
        3 => (LevelSource::Gradient, true),
        4 => (LevelSource::Lod, false),
        5 => (LevelSource::Bias, false),
        6 => (LevelSource::Bias, true),
        _ => (LevelSource::Zero, false),
    };
    Some(SampleForm {
        level,
        compare: field & COMPARE_BIT != 0,
        offset: field & OFFSET_BIT != 0,
        clamp,
    })
}

/// gfx10's `_a` samples (`image_sample_a`, `_b_a`, `_c_a`, `_o_a` and their combinations, at
/// the plain form's number plus 0x80) are the plain forms whose S# may set word 3's reserved
/// bits, which change nothing: the same addresses and the same sample (AnyPS5
/// `RdnaImageOpDecoder.cpp`, `ResourceTracker.cpp:302-335`; rps5e `decode.rs:1540-1555`).
/// Only the implicit and bias levels have one: 0xa2 and 0xa3 and so on are other forms.
pub(crate) fn unadjusted(opcode: u16) -> u16 {
    const ADJUSTED: u16 = 0x80;
    let plain = opcode.wrapping_sub(ADJUSTED);
    let adjustable = |form: SampleForm| {
        matches!(form.level, LevelSource::Implicit | LevelSource::Bias) && !form.clamp
    };
    match (opcode & ADJUSTED != 0)
        .then(|| sample_form(plain))
        .flatten()
    {
        Some(form) if adjustable(form) => plain,
        _ => opcode,
    }
}

/// `image_sample` and its forms.
pub(crate) fn sample_form(opcode: u16) -> Option<SampleForm> {
    form(opcode, SAMPLE)
}

/// `image_gather4` and its forms. Gathers have no derivative forms.
pub(crate) fn gather_form(opcode: u16) -> Option<SampleForm> {
    form(opcode, GATHER).filter(|form| form.level != LevelSource::Gradient)
}
