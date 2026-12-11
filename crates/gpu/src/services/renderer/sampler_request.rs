//! A sampler as a draw binds it, from its S# (kept apart from `request.rs`).

use ash::vk;

#[derive(Clone, Copy)]
pub(crate) struct SamplerSpec {
    pub magnify: vk::Filter,
    pub minify: vk::Filter,
    pub mip: vk::SamplerMipmapMode,
    pub address: [vk::SamplerAddressMode; 3],
    /// The least and greatest level, and what is added to one.
    pub levels: [f32; 2],
    pub bias: f32,
    /// The most samples along a footprint's longer side, before the device's limit.
    pub anisotropy: Option<f32>,
    /// What a border clamp reads outside the image.
    pub border: vk::BorderColor,
}
