//! A display buffer as a host surface, and showing one that nothing was rendered into.

use os::{GuestAccess, RegistryError, Surface};

use super::refuse;
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::platform::Presenter;
use crate::services::tiled_display;

pub(super) fn shape(surface: &Surface) -> Result<SurfaceShape, Error> {
    let shape = SurfaceShape {
        format: DisplayFormat::from_word(surface.pixel_format)?,
        width: surface.width,
        height: surface.height,
        pitch: surface.pitch,
    };
    shape.byte_count().map(|_| shape)
}

/// Shows a display buffer as guest memory holds it, detiled when it is tiled.
pub(super) fn present(
    presenter: &mut Presenter,
    surface: &Surface,
    shape: SurfaceShape,
    memory: &dyn GuestAccess,
) -> Result<(), RegistryError> {
    let picture = match surface.tiled {
        true => Some(tiled_display::read(surface, &shape, memory)?),
        false => None,
    };
    let mut failure = None;
    let shown = presenter.present_surface(shape, |bytes| {
        let row = surface.width as usize * 4;
        match &picture {
            Some(rows) => {
                let padded = bytes.chunks_mut(surface.pitch as usize * 4);
                for (target, source) in padded.zip(rows.chunks(row)) {
                    target[..row].copy_from_slice(source);
                }
            }
            None => failure = memory.read(surface.address, bytes).err(),
        }
        Ok(())
    });
    match failure {
        Some(error) => Err(error),
        None => shown.map_err(|error| refuse("present", error)),
    }
}
