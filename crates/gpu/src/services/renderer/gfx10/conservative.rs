//! Conservative rasterization: `PA_SC_CONSERVATIVE_RASTERIZATION_CNTL` (context `0x313`). Its
//! reset value `0x6000` (and any value outside its fields `0x1f6000`) leaves it off; `0x6001`
//! (`OVER_RAST_ENABLE` with the default fields) overestimates, which the device does by 1/512
//! pixel at most with degenerate triangles drawn (`platform/extras.rs`). Any other value is
//! refused by name, and so are points (only triangles are overestimated).
//!
//! reference-matched: AnyPS5 `Graphics/src/State.cpp:181-190` (`decodeConservativeRasterization`:
//! `(control & ~0x1f6000) == 0` is off, `0x6001` is overestimate, else refused) and `:732`
//! (`requireConservativeTriangles`).

use super::fixed::primitives_are_points;
use super::reader::Reader;
use super::refuse;
use crate::model::Error;

const CONTROL: usize = 0x313;
/// The bits that are no part of the enable and its modes.
const OTHER_FIELDS: u32 = 0x001f_6000;
const OVER_RASTERIZE: u32 = 0x6001;

/// Whether the draw is rasterized conservatively.
pub(super) fn on(reader: Reader<'_>) -> Result<bool, Error> {
    let control = reader.0.context(CONTROL).unwrap_or(0);
    if control & !OTHER_FIELDS == 0 {
        return Ok(false);
    }
    if control != OVER_RASTERIZE {
        return refuse(format!(
            "conservative rasterization other than overestimating: context register \
             {CONTROL:#x} is {control:#x}"
        ));
    }
    if primitives_are_points(reader) {
        return refuse(format!(
            "conservative rasterization of points (context register {CONTROL:#x} is \
             {control:#x}): only triangles are overestimated"
        ));
    }
    Ok(true)
}

#[cfg(test)]
#[path = "tests/conservative.rs"]
mod tests;
