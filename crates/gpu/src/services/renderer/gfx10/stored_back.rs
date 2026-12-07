//! Guest memory that an image a dispatch stored to covers, used again by the queue, a draw or
//! another dispatch. On the console the dispatch wrote its texels there, so the memory is made
//! to hold them first: the device's texels are read back and tiled into it as the T# lays them
//! out, and the device lets its image go. A drawn colour target's memory is made to hold its
//! texels the same way (`target_back.rs`); a depth target's is still refused
//! (`Rendered::check_memory`).

use std::sync::Mutex;

use os::GuestAccess;

use super::super::DeviceRenderer;
use crate::model::Error;
use crate::model::gfx10::stored_images::StoredImage;
use crate::model::gfx10::surfaces::Rendered;

/// The stored images a check found in memory it was asked about, to read back before trying
/// again (a draw can't, inside its build).
#[derive(Default)]
pub(crate) struct Wanted(Mutex<Option<StoredImage>>);

impl Wanted {
    /// `Rendered::check_memory`, noting a stored image the memory is in.
    pub fn check(&self, rendered: &Rendered, address: u64, bytes: u64) -> Result<(), String> {
        if let Some(image) = rendered.stored.overlapping(address, bytes)
            && let Ok(mut wanted) = self.0.lock()
        {
            wanted.get_or_insert(image);
        }
        rendered.check_memory(address, bytes)
    }

    pub fn take(&self) -> Option<StoredImage> {
        self.0.lock().ok().and_then(|mut wanted| wanted.take())
    }
}

impl DeviceRenderer {
    /// Makes the memory hold what dispatches stored there, then answers why it must not be
    /// used, as `Rendered::check_memory`.
    pub fn use_memory(
        &mut self,
        address: u64,
        bytes: u64,
        guest: &dyn GuestAccess,
    ) -> Result<(), String> {
        while let Some(image) = self.rendered.stored.overlapping(address, bytes) {
            self.read_back(&image, guest)
                .map_err(|error| error.to_string())?;
        }
        while let Some(target) = self.rendered.color_in(address, bytes) {
            self.target_back(&target, guest)
                .map_err(|error| error.to_string())?;
        }
        while let Some(target) = self.rendered.stencil_in(address, bytes) {
            self.stencil_back(&target, guest)
                .map_err(|error| error.to_string())?;
        }
        self.rendered.check_memory(address, bytes)
    }

    /// Puts the stored image's texels in its memory. The image is forgotten even when that
    /// fails, so no caller tries again forever.
    pub(crate) fn read_back(
        &mut self,
        image: &StoredImage,
        guest: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let at = image.address();
        self.rendered.stored.forget(at);
        let surface = image.texture.surface()?;
        let layout = surface.layout()?;
        let texel = u64::from(surface.element_bytes);
        let taken = self.recorder.device()?.take_stored(at, texel)?;
        let levels = taken
            .ok_or_else(|| Error::Driver(format!("the device keeps no stored image at {at:#x}")))?;
        if levels.len() != layout.levels.len() {
            let text = format!("the stored image at {at:#x} has {} levels", levels.len());
            return Err(Error::Driver(text));
        }
        let mut raw = vec![0; usize::try_from(image.bytes).unwrap_or(usize::MAX)];
        guest.read(at, &mut raw)?;
        for (level, texels) in layout.levels.iter().zip(&levels) {
            surface.write_level(&mut raw, level, 0, texels)?;
        }
        guest.write(at, &raw)?;
        Ok(())
    }
}
