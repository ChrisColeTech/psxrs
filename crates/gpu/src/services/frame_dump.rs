//! A surface written as a PNG (`PSXRS_X6_FRAME_DUMP`), for the harness and for reading a frame
//! without a window: its own bytes, reordered to R, G, B, A. **Alpha is always written as 255.** A
//! display ignores a surface's alpha, and a picture viewer doesn't: it would show another
//! picture. So what a surface holds as alpha isn't saved.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use super::platform::Presenter;
use crate::constants::{FRAME_DUMP_FLIPS_ENV, FRAME_DUMP_FLIPS_LIMIT, FRAME_DUMP_LIMIT};
use crate::model::{Error, SurfaceShape};

/// Which flips are written: from `first` on, `apart` from each other, `most` of them.
#[derive(Debug, Eq, PartialEq)]
struct Flips {
    first: u64,
    apart: u64,
    most: u64,
}

impl Flips {
    /// The flips that the setting names; without one, the first few.
    fn new(setting: Option<&str>) -> Result<Self, Error> {
        let Some(setting) = setting else {
            return Ok(Self {
                first: 0,
                apart: 1,
                most: FRAME_DUMP_LIMIT,
            });
        };
        let numbers = setting.split_once(':');
        let numbers = numbers.map(|(first, apart)| (first.parse(), apart.parse()));
        match numbers {
            Some((Ok(first), Ok(apart))) if apart > 0 => Ok(Self {
                first,
                apart,
                most: FRAME_DUMP_FLIPS_LIMIT,
            }),
            _ => Err(Error::Request(format!(
                "{FRAME_DUMP_FLIPS_ENV} is {setting:?}, not <first flip>:<how many apart>"
            ))),
        }
    }

    fn has(&self, flip: u64) -> bool {
        let past = flip.checked_sub(self.first);
        past.is_some_and(|past| past.is_multiple_of(self.apart) && past / self.apart < self.most)
    }
}

/// Writes the frame just shown, when there is a folder for it and it is one to write.
pub(super) fn write_flip(
    folder: Option<&Path>,
    flip: u64,
    presenter: &mut Presenter,
) -> Result<(), Error> {
    let Some(folder) = folder else {
        return Ok(());
    };
    let setting = std::env::var_os(FRAME_DUMP_FLIPS_ENV);
    let setting = setting.as_ref().map(|setting| setting.to_string_lossy());
    if Flips::new(setting.as_deref())?.has(flip)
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
    let mut rgba = shape.to_rgba(bytes);
    for texel in rgba.as_chunks_mut::<4>().0 {
        texel[3] = u8::MAX;
    }
    writer
        .write_image_data(&rgba)
        .map_err(|error| fail(error.to_string()))
}

#[cfg(test)]
#[path = "tests/frame_dump.rs"]
mod tests;
