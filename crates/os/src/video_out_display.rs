//! The display mode VideoOut tells the title of. A PS5 title whose `param.json` `attribute3`
//! lacks bit 2 doesn't detect the display's resolution: the system scales a 2160p output to the
//! display itself, so the title is always told of a 2160p display (output status class 2,
//! resolution status 3840 x 2160). A title with the bit, and a PS4 title (`param.sfo`, no
//! `attribute3`), is told of the 1920 x 1080 mode. reference-matched: rps5e
//! `ps5hle/videoout/exports.rs:121-173,446-473`.
//!
//! GTA VI (`attribute3` `0x0a400050`) builds its composites for a 3840 x 2160 output: told of
//! 1080p, it draws its 1920 x 1080 scene with a 2 / 3840 scale into the top-left quarter.

use package::formats::param_json;

use crate::startup_app_param::{PARAM_JSON, whole};
use crate::video_out::VideoOut;
use crate::video_out_constants::*;
use crate::{RegistryError, Vfs};

const NAME: &str = "sceVideoOutGetOutputStatus";

/// The mode a title with this `attribute3` is told of; none for a PS4 title.
fn told_display(attribute3: Option<u32>) -> (u32, u32) {
    match attribute3 {
        Some(bits) if bits & RESOLUTION_DETECTION == 0 => (UHD_WIDTH, UHD_HEIGHT),
        _ => (WIDTH, HEIGHT),
    }
}

impl VideoOut {
    /// Takes the display mode the title in `vfs` is told of from its `param.json`. A title
    /// without one keeps the 1920 x 1080 mode; one without `attribute3` is told of 2160p.
    pub fn take_title_display(&self, vfs: &Vfs) -> Result<(u32, u32), RegistryError> {
        let attribute3 = match whole(vfs, NAME, PARAM_JSON)? {
            None => None,
            Some(bytes) => {
                let read = param_json::integer(PARAM_JSON, &bytes, "attribute3");
                let read =
                    read.map_err(|error| RegistryError::new(NAME, PARAM_JSON, error.to_string()))?;
                Some(read.unwrap_or(0))
            }
        };
        let display = told_display(attribute3);
        self.0.port()?.display = display;
        Ok(display)
    }
}
