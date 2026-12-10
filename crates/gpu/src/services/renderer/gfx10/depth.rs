//! A draw's depth and stencil tests and clears, on the surface `depth_surface` reads: 32-bit
//! float depth with stencil, in 64 KiB depth blocks, one level, one layer and one sample.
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
//! reads neither, so it makes no difference to what that draw leaves. A depth test could read
//! it. `htile` says when the host's image may answer one, and refuses it otherwise. A test on
//! a surface that keeps stencil in its HTILE is always refused. A new surface that a draw
//! reads before any clear of ours starts as its HTILE and stencil plane say (`depth_start`).

use super::depth_surface::{HTILE, STENCIL_READ_ONLY, Z_READ_ONLY, device_format, surface};
use super::htile::Use;
use super::reader::Reader;
use super::refuse;
use crate::constants::gfx10_draw::*;
use crate::model::Error;
use crate::model::gfx10::surfaces::{Format, Target};
use crate::model::pipeline_state::DepthTest;
use crate::model::stencil_state;
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use crate::services::renderer::stencil;
use ash::vk;

/// The stencil state of front and back faces.
type Faces = (vk::StencilOpState, vk::StencilOpState);
const STENCIL_TEST: u32 = 1;
const DEPTH_TEST: u32 = 2;
const DEPTH_WRITE: u32 = 4;
const BOUNDS_TEST: u32 = 8;
const CONDITIONAL_COLOR: u32 = 0xc000_0000;
const CLEAR_BOTH: u32 = 3;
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
    let view = reader.get(DEPTH_VIEW)?;
    let (z_only, stencil_only) = (view & Z_READ_ONLY != 0, view & STENCIL_READ_ONLY != 0);
    if clears && (z_only || stencil_only) {
        return refuse(format!(
            "a clear of a depth surface with a read-only view: context register {DEPTH_VIEW:#x} \
             is {view:#x}"
        ));
    }
    let stencil_info = reader.get(STENCIL_INFO)?;
    let htile = match (target.layout.htile, stencil_info & HTILE != 0, clears) {
        (0, ..) | (_, false, true) => None,
        (_, true, true) => Some(Use::Clears(target)),
        // A stencil test alone reads the stencil plane, which this HTILE doesn't describe.
        (_, true, false) if control & DEPTH_TEST == 0 => None,
        (_, true, false) => Some(Use::Tests(target)),
        (at, false, false) => {
            return refuse(format!(
                "a depth test on a surface that keeps stencil in its HTILE at {at:#x}: context \
                 register {STENCIL_INFO:#x} is {stencil_info:#x}"
            ));
        }
    };
    let mut depth = Depth {
        // The stencil plane is read back into memory when a dispatch reads it
        // (`gfx10/stencil_back.rs`), so no texture is bound as it.
        spec: DepthSpec::new(TargetSpec {
            address: target.address,
            width: target.layout.width,
            height: target.layout.height,
            format: format(&target)?,
            levels: target.layout.levels,
            level: target.layout.level,
            layers: 1,
            layer: 0,
        }),
        target,
        test: DepthTest {
            test: control & DEPTH_TEST != 0,
            write: control & (DEPTH_TEST | DEPTH_WRITE) == DEPTH_TEST | DEPTH_WRITE && !z_only,
            compare: control >> 4 & 7,
            stencil: control & STENCIL_TEST != 0,
        },
        stencil: None,
        clear: None,
        htile,
    };
    if !clears {
        depth.stencil = tested_stencil(reader, control)?;
        if stencil_only {
            let kept = |face: vk::StencilOpState| vk::StencilOpState {
                write_mask: 0,
                ..face
            };
            depth.stencil = depth.stencil.map(|(front, back)| (kept(front), kept(back)));
        }
        if depth.stencil.is_some() && target.layout.stencil == 0 {
            return refuse(format!(
                "a stencil test on the depth surface at {:#x}, which has no stencil plane",
                target.address
            ));
        }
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

/// The device's format of the surface `depth_surface::surface` read.
fn format(target: &Target) -> Result<vk::Format, Error> {
    let Format::Depth(depth) = target.layout.format else {
        return refuse(format!(
            "a depth surface at {:#x} of a colour format",
            target.address
        ));
    };
    let found = device_format(depth, target.layout.stencil != 0);
    found.map_or_else(|| refuse(format!("depth format {depth}")), Ok)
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
