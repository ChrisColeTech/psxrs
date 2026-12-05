//! What joins created shader objects for a draw: the primitive state, and which of the
//! geometry stage's outputs each pixel input reads. Both fill `(register, value)` pairs in the
//! title's memory, and the title gives them to the GPU.
//!
//! reference-matched: rps5e `agc/shader.rs:426-505,625-794`, AnyPS5
//! `Shader/src/{PrimState,InterpolantMapping,ShaderUtils}.cpp`. Both agree on the primitive
//! state and on the mapping of inputs, half-float ones included (rps5e's `interpolant_value2`
//! and AnyPS5's `CreateInterpolantValueSplitF16` give the same bits for `_10000`). They stop on
//! different bad arguments; here rps5e's error is answered for a missing or wrong stage. Not
//! implemented, and stopped by name: a hull stage and a primitive type AnyPS5 does not know.

use super::object::{INPUTS, OUTPUTS, SPECIALS, stage, wide, word};
use super::{INVALID_ARGUMENT, Row, refuse, value};
use crate::gnm_packets::{read, write};
use crate::{Args, RegistryError};

const PRIMITIVE: &str = "sceAgcCreatePrimState";
const MAPPING: &str = "sceAgcCreateInterpolantMapping_10000";
const GEOMETRY: u8 = 2;
const INPUT_COUNT: u64 = 0x50;
const OUTPUT_COUNT: u64 = 0x54;

const GE_CONTROL: usize = 0;
const STAGES: usize = 2;
const OUTPUT_PRIMITIVE: usize = 8;
const USER_VGPRS: usize = 10;
const SPECIAL_WORDS: usize = 12;
const STAGES_REGISTER: u32 = 0x2d5;
const GE_CONTROL_REGISTER: u32 = 0x25b;
const OUTPUT_PRIMITIVE_REGISTER: u32 = 0x29b;
const PRIMITIVE_REGISTER: u32 = 0x242;
/// The geometry shader proper decides the output primitive itself.
const GEOMETRY_ENABLED: u32 = 1 << 5;

const INTERPOLANTS: usize = 32;
const FIRST_INTERPOLANT: u32 = 0x191;
const HALF_FLOAT: u32 = 3 << 20;
const FLAT: u32 = 1 << 22;
const CUSTOM: u32 = 1 << 24;
/// The input reads its default value.
const USE_DEFAULT: u32 = 1 << 5;
const FLAT_SHADE: u32 = 1 << 10;
const HALF_INTERPOLATION: u32 = 1 << 19;
const USE_DEFAULT_HIGH: u32 = 1 << 20;

pub(super) const FUNCTIONS: [Row; 2] = [
    ("D9sr1xGUriE", PRIMITIVE, 5, primitive_state),
    ("dbOlWdppb4o", MAPPING, 3, mapping),
];

/// What the geometry stage outputs for a primitive type: points, lines, triangles,
/// two-dimensional rectangles, or the older rectangle list.
fn output_primitive(primitive: u32) -> Option<u32> {
    Some(match primitive {
        1 => 0,
        2 | 3 | 10 | 11 | 18 => 1,
        0 | 4..=6 | 9 | 12 | 13 | 19..=21 => 2,
        7 => 3,
        17 => 4,
        _ => return None,
    })
}

/// `(context pairs[2], user-config pairs[3], hull, geometry, primitive type)`; either output
/// may be null.
fn primitive_state(args: &dyn Args) -> Result<u64, RegistryError> {
    let (context, config) = (value(args, 0), value(args, 1));
    let (hull, geometry) = (value(args, 2), value(args, 3));
    let primitive = value(args, 4) as u32;
    if context == 0 && config == 0 {
        return Ok(0);
    }
    if geometry == 0 || stage(args, geometry)? != GEOMETRY {
        return Ok(INVALID_ARGUMENT);
    }
    let specials = wide(args, geometry + SPECIALS)?;
    if specials == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let output = output_primitive(primitive);
    let output = output.filter(|_| hull == 0).ok_or_else(|| {
        refuse(
            PRIMITIVE,
            format!("primitive type {primitive}, hull {hull:#x}"),
        )
    })?;
    let words = read(args, specials, SPECIAL_WORDS)?;
    let pair = |at: usize| [words[at], words[at + 1]];
    let stages = pair(STAGES);
    let mut out = [OUTPUT_PRIMITIVE_REGISTER, output];
    if stages[1] & GEOMETRY_ENABLED != 0 {
        out = pair(OUTPUT_PRIMITIVE);
    }
    let control = pair(GE_CONTROL);
    let found = [stages[0], control[0], out[0]];
    if found
        != [
            STAGES_REGISTER,
            GE_CONTROL_REGISTER,
            OUTPUT_PRIMITIVE_REGISTER,
        ]
    {
        return Err(refuse(PRIMITIVE, format!("special registers {found:x?}")));
    }
    if context != 0 {
        write(args, context, [stages, out].as_flattened())?;
    }
    if config != 0 {
        let primitive = [PRIMITIVE_REGISTER, primitive];
        let all = [control, pair(USER_VGPRS), primitive];
        write(args, config, all.as_flattened())?;
    }
    Ok(0)
}

/// `(pairs[32], geometry, pixel)`: one pair per pixel input, then the identity.
fn mapping(args: &dyn Args) -> Result<u64, RegistryError> {
    let (pairs, geometry, pixel) = (value(args, 0), value(args, 1), value(args, 2));
    if pairs == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let mut values: Vec<u32> = (0..INTERPOLANTS as u32).collect();
    let inputs = match pixel {
        0 => Vec::new(),
        _ => semantics(args, pixel + INPUTS, word(args, pixel + INPUT_COUNT)?)?,
    };
    if !inputs.is_empty() {
        if geometry == 0 || inputs.len() > INTERPOLANTS {
            return Ok(INVALID_ARGUMENT);
        }
        let count = word(args, geometry + OUTPUT_COUNT)? >> 16;
        let outputs = semantics(args, geometry + OUTPUTS, count)?;
        for (value, input) in values.iter_mut().zip(inputs) {
            let output = outputs.iter().find(|output| (*output ^ input) & 0xff == 0);
            *value = interpolant(input, output.copied());
        }
    }
    let table: Vec<u32> = (FIRST_INTERPOLANT..)
        .zip(values)
        .flat_map(|(register, value)| [register, value])
        .collect();
    write(args, pairs, &table)?;
    Ok(0)
}

/// The semantics a field points at. A count of them without any is refused.
fn semantics(args: &dyn Args, field: u64, count: u32) -> Result<Vec<u32>, RegistryError> {
    match (wide(args, field)?, count) {
        (_, 0) => Ok(Vec::new()),
        (0, _) | (_, 257..) => Err(refuse(MAPPING, format!("{count} semantics"))),
        (address, _) => read(args, address, count as usize),
    }
}

/// How a pixel input reads the output it matches, if any: the output's location, its default
/// value (bits 8-9), and flat shading; a half-float input (`half_interpolant`) also its halves.
fn interpolant(input: u32, output: Option<u32>) -> u32 {
    if input & HALF_FLOAT != 0 {
        return half_interpolant(input, output);
    }
    let default = (input >> 28 & 3) << 8;
    let Some(output) = output else {
        return default | USE_DEFAULT;
    };
    let custom = if input & CUSTOM != 0 { USE_DEFAULT } else { 0 };
    let flat = input & (FLAT | CUSTOM) != 0;
    let shade = if flat { FLAT_SHADE } else { 0 };
    default | custom | shade | output >> 8 & 0x1f
}

/// A half-float input (mode, bits 20-21: 1 low half, 2 high half only, 3 both): half-float
/// interpolation (bit 19), which halves are valid (bits 24-25, from the input's bits 20-21),
/// each half's "use the default" (bit 5 the low or only half, bit 20 the high) when the output
/// does not write it, and each half's default (bits 8-9 and 21-22; a high-only input takes the
/// high default for both).
fn half_interpolant(input: u32, output: Option<u32>) -> u32 {
    let mut value = (input << 4 & 0x0300_0000) | HALF_INTERPOLATION;
    let common = output.map_or(0, |output| input & output);
    let high_default = input >> 30 & 3;
    if input >> 20 & 3 == 2 {
        if common & 0x0020_0000 == 0 {
            value |= USE_DEFAULT;
        }
        value |= high_default << 21 | high_default << 8;
    } else {
        if common & 0x0010_0000 == 0 {
            value |= USE_DEFAULT;
        }
        if common & 0x0020_0000 == 0 {
            value |= USE_DEFAULT_HIGH;
        }
        value |= high_default << 21 | (input >> 28 & 3) << 8;
    }
    let Some(output) = output else {
        return value;
    };
    let flat = input & (FLAT | CUSTOM) != 0;
    value | if flat { FLAT_SHADE } else { 0 } | output >> 8 & 0x1f
}
