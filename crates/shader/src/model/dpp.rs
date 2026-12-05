use super::Control;
use super::gfx10::DppControl;

/// gfx10 DPP16: the operation runs with its first source read from another lane of the
/// wave (`translate/dpp.rs`). It runs with `Control::Modifiers` (`absolute` and `negate`,
/// one bit per source) when `long`, as the VOP3 form would; otherwise with none.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dpp {
    pub lanes: DppControl,
    pub long: bool,
    pub absolute: u8,
    pub negate: u8,
}

/// What a lane whose source lane is off reads (rps5e `translate/vector.rs`, permlanes): with
/// `fetch_inactive` the register as it is; otherwise 0 with `bound_zero`, and without it the
/// lane keeps its own destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaneFlags {
    pub fetch_inactive: bool,
    pub bound_zero: bool,
}

impl Dpp {
    /// The control the operation itself runs with, on the value read from the other lane.
    pub fn operation(&self) -> Control {
        if !self.long {
            return Control::None;
        }
        Control::Modifiers {
            absolute: self.absolute,
            negate: self.negate,
            clamp: false,
            output: 0,
        }
    }
}
