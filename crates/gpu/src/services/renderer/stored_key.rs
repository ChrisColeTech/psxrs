use ash::vk;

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
