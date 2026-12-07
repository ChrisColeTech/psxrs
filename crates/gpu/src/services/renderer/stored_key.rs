use ash::vk;

use crate::services::renderer::textures::target_views::view_family;

/// What an image a dispatch stored to is, which the device keeps (`platform/render/stored.rs`):
/// two dispatches with the same key store to one device image.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StoredKey {
    pub address: u64,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub volume: bool,
    pub line: bool,
    pub levels: u32,
    pub layers: u32,
}

impl StoredKey {
    /// Whether an image kept as `self` is the one `read` reads: the same but for a format of
    /// the same family, which the device image is viewed in (an 8_8_8_8 image stored as UINT
    /// is sampled as SRGB, the texture unit decoding the same bytes).
    pub fn is_read_as(&self, read: &StoredKey) -> bool {
        let family = view_family(self.format).contains(&read.format);
        *self == *read
            || (family
                && Self {
                    format: self.format,
                    ..*read
                } == *self)
    }
}
