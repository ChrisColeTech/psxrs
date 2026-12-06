//! Point lists (primitive type 1). reference-matched: rps5e `render/mod.rs:227,244` (type 1 is
//! a point list) and AnyPS5 `State.cpp:238-250` (`PA_SU_POINT_SIZE` and `PA_SU_POINT_MINMAX`,
//! `USE_VTX_POINT_SIZE`).
//!
//! **The output primitive** (`VGT_GS_OUT_PRIM_TYPE`, `0x29b`) is the point list (0) or the
//! triangle strip (2) that GTA VI sets with its other types. With the pass-through stages
//! (`0x2d5`, checked by the program) each input primitive goes through as it is, and both
//! references draw type 1 as points from the type alone, without reading `0x29b` (AnyPS5
//! `State.cpp:233`, rps5e `render/mod.rs:244`). Any other value is refused.
//!
//! **A point is one pixel.** `PA_SU_POINT_SIZE` (`0x280`) keeps half the width and height in
//! 12.4 fixed point, and a clear leaves `0x00080008` (`data/gfx10_context_defaults.tsv`): half a
//! pixel each way. Neither it nor `PA_SU_POINT_MINMAX` (`0x281`) is in `CONTEXT_KNOWN`, so any
//! other size stops the draw by name. The device draws a point whose program writes no size as
//! 1.0 when `VK_KHR_maintenance5` is on; a device without it is refused. A size from the vertex
//! program (`PA_CL_VS_OUT_CNTL` bit 16) is refused too.

use ash::vk;

use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::{OUTPUT_PRIMITIVE, POSITION_CONTROL, PRIMITIVE};
use crate::model::Error;

pub(super) const POINTS: u32 = 1;
const VERTEX_POINT_SIZE: u32 = 1 << 16;

/// Refuses a point list that isn't drawn one pixel a point. `default_size` says the device
/// gives a point whose program writes no size one pixel (`VK_KHR_maintenance5`).
pub(super) fn check(
    reader: Reader<'_>,
    topology: vk::PrimitiveTopology,
    default_size: bool,
) -> Result<(), Error> {
    if topology != vk::PrimitiveTopology::POINT_LIST {
        return Ok(());
    }
    if !default_size {
        return refuse("a point list on a device without VK_KHR_maintenance5's point size of one");
    }
    let control = reader.get(POSITION_CONTROL)?;
    if control & VERTEX_POINT_SIZE != 0 {
        return refuse(format!(
            "points sized by the vertex program: context register {POSITION_CONTROL:#x} is \
             {control:#x}"
        ));
    }
    Ok(())
}

/// The output primitive a point list may have: the register's, when it is 0 or 2, and else 0,
/// which `fixed::primitives` then refuses the register's value for.
pub(super) fn output(reader: Reader<'_>) -> Result<u32, Error> {
    let output = reader.get(OUTPUT_PRIMITIVE)?;
    Ok(if [0, 2].contains(&output) { output } else { 0 })
}

/// The primitive class the pixel program's ancillary input holds: 0 points, 2 triangles, 3
/// rectangles.
pub(super) fn class(reader: Reader<'_>, rectangle_list: bool) -> u32 {
    match (rectangle_list, reader.0.user_config(PRIMITIVE)) {
        (true, _) => 3,
        (false, POINTS) => 0,
        _ => 2,
    }
}
