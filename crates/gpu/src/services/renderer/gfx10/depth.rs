//! A draw's depth and stencil surface: 32-bit float depth with stencil, in 64 KiB depth blocks,
//! one level, one layer and one sample.
//!
//! reference-matched: rps5e `ps5gpu/src/render/mod.rs:1276-1367` and AnyPS5
//! `Graphics/src/State.cpp:491-647,1818-1840`, which agree on every field below.
//!
//! **`DB_DEPTH_CONTROL` (`0x200`):** bit 0 is the stencil test, 1 the depth test, 2 the depth
//! write (only with the test), 3 the depth bounds test, 4-6 the depth compare, 7 separate
//! stencil state for back faces, 8-10 and 20-22 the front and back stencil compares, and 30
//! and 31 colour writes that depend on the depth test. So `0x7007b0` has every test, the depth
//! write and the conditional colour writes **off**. What else it has (less or equal, both
//! stencil compares always, separate back faces) belongs to tests that are off.
//!
//! **The stencil test** reads `DB_STENCIL_CONTROL` (`0x10b`) and the front and back reference
//! words (`0x10c`, `0x10d`) as the PS4 path does (`model::stencil_state`), with or without
//! the depth test; GTA VI's `0x700771` is a stencil test with the depth test off.
//!
//! **A clear** (`DB_RENDER_CONTROL` bits 0 and 1) writes the clear values where the draw
//! covers, and no test can stop it. It is drawn as AnyPS5 does: depth passes always, and the
//! viewport gives every pixel the clear depth. rps5e clears the draw's scissor rectangle,
//! which is the same when the draw covers it.
//!
//! **HTILE:** the DB reads it only to learn the old depth and stencil. A draw that clears both
//! reads neither, so it makes no difference to what that draw leaves. A test could read it.
//! `htile` says when the host's image may answer one, and refuses it otherwise. A test on a
//! surface that keeps stencil in its HTILE is always refused.

use ash::vk;

use super::htile::Use;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{BLOCK_BYTES, DEPTH_BLOCKS, Format, Layout, Target};
use crate::model::pipeline_state::DepthTest;
use crate::model::stencil_state;
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use crate::services::renderer::stencil;

/// The stencil state of front and back faces.
type Faces = (vk::StencilOpState, vk::StencilOpState);

const STENCIL_TEST: u32 = 1;
const DEPTH_TEST: u32 = 2;
const DEPTH_WRITE: u32 = 4;
const BOUNDS_TEST: u32 = 8;
const CONDITIONAL_COLOR: u32 = 0xc000_0000;
const CLEAR_BOTH: u32 = 3;
const FLOAT_DEPTH: u32 = 3;
const SWIZZLE_BITS: u32 = 0x1f0;
const HTILE: u32 = 1 << 29;
/// How precisely HTILE keeps a depth range.
const RANGE_PRECISION: u32 = 1 << 31;
const ALWAYS: u32 = 7;

pub(super) struct Depth {
    pub spec: DepthSpec,
    pub target: Target,
    pub test: DepthTest,
    pub stencil: Option<Faces>,
    /// The depth every pixel gets, in a draw that clears.
    pub clear: Option<f32>,
    pub htile: Option<Use>,
}

pub(super) const OFF: DepthTest = DepthTest {
    test: false,
    write: false,
    compare: 0,
    stencil: false,
};

/// The surface the draw tests or clears, or `None` when it does neither.
pub(super) fn depth(reader: Reader<'_>) -> Result<Option<Depth>, Error> {
    let render = reader.only(RENDER_CONTROL, CLEAR_BOTH, "depth render control")?;
    if ![0, CLEAR_BOTH].contains(&render) {
        return refuse(format!(
            "a clear of depth or stencil alone: context register {RENDER_CONTROL:#x} is \
             {render:#x}"
        ));
    }
    let clears = render == CLEAR_BOTH;
    let control = reader.get(DEPTH_CONTROL)?;
    if !clears && control & (STENCIL_TEST | DEPTH_TEST | BOUNDS_TEST | CONDITIONAL_COLOR) == 0 {
        return Ok(None);
    }
    if control & (BOUNDS_TEST | CONDITIONAL_COLOR) != 0 {
        return refuse(format!(
            "a depth bounds test or conditional colour writes: context register \
             {DEPTH_CONTROL:#x} is {control:#x}"
        ));
    }
    let target = surface(reader)?;
    let stencil_info = reader.get(STENCIL_INFO)?;
    let htile = match (target.layout.htile, stencil_info & HTILE != 0, clears) {
        (0, ..) | (_, false, true) => None,
        (_, true, true) => Some(Use::Clears(target)),
        (_, true, false) => Some(Use::Tests(target)),
        (at, false, false) => {
            return refuse(format!(
                "a depth test on a surface that keeps stencil in its HTILE at {at:#x}: context \
                 register {STENCIL_INFO:#x} is {stencil_info:#x}"
            ));
        }
    };
    let mut depth = Depth {
        spec: DepthSpec {
            target: TargetSpec {
                address: target.address,
                width: target.layout.width,
                height: target.layout.height,
                format: vk::Format::D32_SFLOAT_S8_UINT,
            },
            clear: None,
            stencil_clear: None,
        },
        target,
        test: DepthTest {
            test: control & DEPTH_TEST != 0,
            write: control & (DEPTH_TEST | DEPTH_WRITE) == DEPTH_TEST | DEPTH_WRITE,
            compare: control >> 4 & 7,
            stencil: control & STENCIL_TEST != 0,
        },
        stencil: None,
        clear: None,
        htile,
    };
    if !clears {
        depth.stencil = tested_stencil(reader, control)?;
    } else {
        (depth.test.test, depth.test.stencil) = (true, false);
        let value = reader.float(DEPTH_CLEAR)?;
        if !(0.0..=1.0).contains(&value) {
            return refuse(format!("a depth clear to {value}"));
        }
        let replace = vk::StencilOp::REPLACE;
        let face = vk::StencilOpState {
            fail_op: replace,
            pass_op: replace,
            depth_fail_op: replace,
            compare_op: vk::CompareOp::ALWAYS,
            compare_mask: 0xff,
            write_mask: 0xff,
            reference: reader.only(STENCIL_CLEAR, 0xff, "a stencil clear")?,
        };
        (depth.test.write, depth.test.compare) = (true, ALWAYS);
        (depth.stencil, depth.clear) = (Some((face, face)), Some(value));
    }
    Ok(Some(depth))
}

/// The stencil test's state for both faces, or `None` when it is off. Operations the device
/// can't do as the console does are refused by name (`renderer::stencil`).
fn tested_stencil(reader: Reader<'_>, control: u32) -> Result<Option<Faces>, Error> {
    if control & STENCIL_TEST == 0 {
        return Ok(None);
    }
    let operations = reader.get(STENCIL_CONTROL)?;
    let references = [
        reader.get(STENCIL_CONTROL + 1)?,
        reader.get(STENCIL_CONTROL + 2)?,
    ];
    let read = stencil_state::from_words(control, operations, references);
    read.as_ref().map(stencil::state).transpose()
}

fn surface(reader: Reader<'_>) -> Result<Target, Error> {
    let bits = 3 | SWIZZLE_BITS | HTILE | RANGE_PRECISION;
    let depth = reader.only(DEPTH_INFO, bits, "a depth surface")?;
    // Bit 29 keeps stencil out of HTILE.
    let stencil = reader.only(STENCIL_INFO, 1 | SWIZZLE_BITS | HTILE, "a stencil surface")?;
    let swizzle = |info: u32| info >> 4 & 0x1f;
    let blocks = [depth, stencil]
        .iter()
        .all(|info| swizzle(*info) == DEPTH_BLOCKS);
    if depth & 3 != FLOAT_DEPTH || stencil & 1 == 0 || !blocks {
        return refuse(format!(
            "a depth and stencil surface: context registers {DEPTH_INFO:#x} and \
             {STENCIL_INFO:#x} are {depth:#x} and {stencil:#x}"
        ));
    }
    reader.equals(DEPTH_VIEW, 0, "a depth surface's view")?;
    let base = |index| reader.address(DEPTH_BASES + index, DEPTH_BASES_HIGH + index);
    let bases = [base(0)?, base(1)?, base(2)?, base(3)?];
    let [address, stencil, ..] = bases;
    let placed = |base: u64| base != 0 && base.is_multiple_of(BLOCK_BYTES);
    if bases[2..] != bases[..2] || !placed(address) || !placed(stencil) {
        return refuse(format!(
            "a depth and stencil surface read at {address:#x} and {stencil:#x}, and written at \
             {:#x} and {:#x}",
            bases[2], bases[3]
        ));
    }
    let htile = match depth & HTILE {
        0 => 0,
        _ => reader.address(HTILE_BASE, HTILE_BASE_HIGH)?,
    };
    if depth & HTILE != 0 && htile == 0 {
        return refuse("a depth surface with HTILE on and no address for it");
    }
    let size = reader.only(DEPTH_SIZE, 0x3fff_3fff, "a depth surface's size")?;
    let layout = Layout {
        width: (size & 0x3fff) + 1,
        height: (size >> 16 & 0x3fff) + 1,
        swizzle: DEPTH_BLOCKS,
        format: Format::Depth(FLOAT_DEPTH),
        htile,
        stencil,
    };
    Ok(Target { address, layout })
}
