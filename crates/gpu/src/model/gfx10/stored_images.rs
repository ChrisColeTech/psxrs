//! The images dispatches stored to. The device keeps each (`platform/render/stored.rs`) by its
//! address, as it keeps a render target, so its guest memory doesn't hold what was stored until
//! the device's texels are read back into it (`renderer/gfx10/stored_back.rs`), which happens
//! when that memory is used again. A draw samples the device's image only as the texels it was
//! stored as.

use crate::model::descriptors::Texture;

/// One stored image: its texture in memory (as `descriptors::Image::in_memory` gives it), and
/// all the bytes its T# covers.
#[derive(Clone, Copy, Debug)]
pub struct StoredImage {
    pub texture: Texture,
    pub bytes: u64,
}

impl StoredImage {
    pub fn address(&self) -> u64 {
        self.texture.address
    }

    pub fn overlaps(&self, address: u64, bytes: u64) -> bool {
        let end = self.address().saturating_add(self.bytes);
        bytes != 0 && self.address() < address.saturating_add(bytes) && address < end
    }

    /// Why a texture can't be read from the device's image: another format, size or
    /// arrangement than the dispatch stored. `None` if it can.
    pub fn refuses(&self, texture: &Texture) -> Option<String> {
        let shape = |it: &Texture| {
            let size = [it.width, it.height, it.depth, it.levels, it.kind];
            (it.data_format, it.number_format, size, it.tile_mode)
        };
        let (stored, read) = (shape(&self.texture), shape(texture));
        (stored != read).then(|| {
            format!(
                "the image at {:#x} that a dispatch stored as (format, number, [size, levels, \
                 type], tiling) {stored:?}, read as {read:?}",
                self.address()
            )
        })
    }
}

#[derive(Debug, Default)]
pub struct StoredImages(Vec<StoredImage>);

impl StoredImages {
    /// The image stored to at exactly this address.
    pub fn at(&self, address: u64) -> Option<&StoredImage> {
        self.0.iter().find(|it| it.address() == address)
    }

    /// Records a store; it replaces what was stored at the same address.
    pub fn store(&mut self, image: StoredImage) {
        self.0.retain(|it| it.address() != image.address());
        self.0.push(image);
    }

    /// The first stored image that the memory overlaps.
    pub fn overlapping(&self, address: u64, bytes: u64) -> Option<StoredImage> {
        self.0
            .iter()
            .find(|it| it.overlaps(address, bytes))
            .copied()
    }

    /// Forgets the image at `address`: its memory holds its texels again.
    pub fn forget(&mut self, address: u64) {
        self.0.retain(|it| it.address() != address);
    }
}
