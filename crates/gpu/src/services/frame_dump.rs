//! A flipped surface written as a PNG (`PSXRS_X6_FRAME_DUMP`): the surface's own bytes, reordered
//! to R, G, B, A and nothing else, for the harness and for reading a frame without a window.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use super::platform::Presenter;
use crate::constants::FRAME_DUMP_LIMIT;
use crate::model::{Error, SurfaceShape};

/// Writes the frame just shown, when there is a folder for it and it is one of the first.
pub(super) fn write_flip(
    folder: Option<&Path>,
    flip: u64,
    presenter: &mut Presenter,
) -> Result<(), Error> {
    if let Some(folder) = folder
        && flip < FRAME_DUMP_LIMIT
        && let Some((shape, bytes)) = presenter.last_surface()?
    {
        write(folder, &format!("flip-{flip:04}"), &shape, &bytes)?;
    }
    Ok(())
}

pub(crate) fn write(
    folder: &Path,
    name: &str,
    shape: &SurfaceShape,
    bytes: &[u8],
) -> Result<(), Error> {
    let path = folder.join(format!("{name}.png"));
    let fail = |error: String| Error::Request(format!("{}: {error}", path.display()));
    std::fs::create_dir_all(folder).map_err(|error| fail(error.to_string()))?;
    let file = File::create(&path).map_err(|error| fail(error.to_string()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), shape.width, shape.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|error| fail(error.to_string()))?;
    writer
        .write_image_data(&shape.to_rgba(bytes))
        .map_err(|error| fail(error.to_string()))
}
