//! Showing and saving what was rendered. A flip sends the draws recorded so far without
//! waiting for them: its present follows them in queue order and its copy's barrier orders
//! after them, so the present's own completion is the frame's (Tetris residual, fix 2). Saving
//! finishes them first.

use std::path::Path;

use super::DeviceRenderer;
use crate::model::{DisplayFormat, Error, SurfaceShape};
use crate::services::flushes::Flush;
use crate::services::frame_dump;
use crate::services::platform::Presenter;

impl DeviceRenderer {
    /// Shows what was rendered into a display buffer; false when nothing was.
    pub fn present(
        &mut self,
        presenter: &mut Presenter,
        address: u64,
        shape: SurfaceShape,
    ) -> Result<bool, Error> {
        // Sent, not waited for: the batch retires when its slot is next needed (P05 overlap).
        let mut device = self.recorder.device()?;
        device.send(Flush::TargetShown)?;
        presenter.present_target(&mut device, address, shape)
    }

    /// A frame in progress, for the frame dump: every 8-bit colour target drawn into so far,
    /// as `submit-<n>-<address>.png`.
    pub fn dump_targets(&mut self, folder: &Path, submit: u64) -> Result<(), Error> {
        use ash::vk::Format;
        let mut device = self.recorder.device()?;
        for spec in device.drawn_targets() {
            let format = match spec.format {
                Format::B8G8R8A8_UNORM | Format::B8G8R8A8_SRGB => DisplayFormat::Bgra8Srgb,
                Format::R8G8B8A8_UNORM | Format::R8G8B8A8_SRGB => DisplayFormat::Rgba8Srgb,
                _ => continue,
            };
            let (width, height) = (spec.width, spec.height);
            let Some(rows) = device.read_target(spec.address, width, height)? else {
                continue;
            };
            let shape = SurfaceShape {
                format,
                width,
                height,
                pitch: width,
            };
            let name = format!("submit-{submit:04}-{:x}", spec.address);
            frame_dump::write(folder, &name, &shape, &rows)?;
        }
        Ok(())
    }
}
