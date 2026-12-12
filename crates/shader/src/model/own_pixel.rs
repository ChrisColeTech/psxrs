//! The images a pixel program reads only at the fragment's own pixel (ISSREF item 6): every use
//! is a texel load at level 0 whose coordinates are the pixel's window position, converted to
//! integers, of a plain 2D image. A draw whose colour target is such an image may read it from
//! the attachment itself (framebuffer fetch) instead of from a copy made before the draw.

use std::collections::HashSet;

use super::{ImageShape, Input, Program, UnaryOp, ValueId, ValueKind};

/// The image values whose every use is an own-pixel texel load.
pub(crate) fn own_pixel_images(program: &Program) -> HashSet<ValueId> {
    let (mut own, mut other) = (HashSet::new(), HashSet::new());
    for value in &program.values {
        match &value.kind {
            ValueKind::Texel {
                image,
                coordinates,
                lod,
            } if at_own_pixel(program, *image, coordinates, *lod) => {
                own.insert(*image);
            }
            kind => other.extend(kind.operands()),
        }
    }
    for operation in &program.block {
        other.extend(operation.operands());
    }
    own.retain(|image| !other.contains(image));
    own
}

/// Whether the load is of a plain 2D image, at level 0, at the pixel's own position.
fn at_own_pixel(program: &Program, image: ValueId, at: &[ValueId], lod: Option<ValueId>) -> bool {
    let kind = |id: ValueId| program.values.get(id.0 as usize).map(|value| &value.kind);
    let plain = matches!(
        kind(image),
        Some(ValueKind::Image {
            shape: ImageShape::Plane,
            ..
        })
    );
    let level_zero = lod.is_none_or(|lod| matches!(kind(lod), Some(ValueKind::Constant(0))));
    let position = |id: ValueId, axis: u8| match kind(id) {
        Some(ValueKind::Unary {
            op: UnaryOp::FloatToUnsigned | UnaryOp::FloatToSigned,
            value,
        }) => matches!(
            kind(*value),
            Some(ValueKind::Input(Input::FragmentPosition(it))) if *it == axis
        ),
        _ => false,
    };
    plain && level_zero && at.len() == 2 && position(at[0], 0) && position(at[1], 1)
}
