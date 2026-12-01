//! A flipped surface written as a PNG (`PSXRS_X6_FRAME_DUMP`): the surface's own bytes, reordered
//! to R, G, B, A and nothing else, for the harness and for reading a frame without a window.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::model::{Error, SurfaceShape};

pub(crate) fn write(
    folder: &Path,
    flip: u64,
    shape: &SurfaceShape,
    bytes: &[u8],
) -> Result<(), Error> {
    let path = folder.join(format!("flip-{flip:04}.png"));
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
