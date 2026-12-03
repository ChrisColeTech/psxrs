//! The complete sampler creation input. Float equality is bit equality, including NaNs/-0.
use crate::services::renderer::request::SamplerSpec;
use ash::vk;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct SamplerKey {
    pub flags: vk::SamplerCreateFlags,
    pub magnify: vk::Filter,
    pub minify: vk::Filter,
    pub mip: vk::SamplerMipmapMode,
    pub address: [vk::SamplerAddressMode; 3],
    pub bias: u32,
    pub anisotropy: bool,
    pub maximum: u32,
    pub compare: bool,
    pub operation: vk::CompareOp,
    pub levels: [u32; 2],
    pub border: vk::BorderColor,
    pub unnormalized: bool,
}

impl SamplerKey {
    pub fn new(spec: &SamplerSpec, greatest: Option<f32>) -> Self {
        let SamplerSpec {
            magnify,
            minify,
            mip,
            address,
            levels,
            bias,
            anisotropy,
        } = *spec;
        let effective = anisotropy.zip(greatest);
        Self {
            flags: vk::SamplerCreateFlags::empty(),
            magnify,
            minify,
            mip,
            address,
            bias: bias.to_bits(),
            anisotropy: effective.is_some(),
            maximum: effective
                .map_or(1.0, |(wanted, greatest)| wanted.min(greatest))
                .to_bits(),
            compare: false,
            operation: vk::CompareOp::NEVER,
            levels: levels.map(f32::to_bits),
            border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            unnormalized: false,
        }
    }

    /// Construction depends on this key alone; no omitted request/device state can enter it.
    pub fn info(&self) -> vk::SamplerCreateInfo<'static> {
        let Self {
            flags,
            magnify,
            minify,
            mip,
            address,
            bias,
            anisotropy,
            maximum,
            compare,
            operation,
            levels,
            border,
            unnormalized,
        } = *self;
        vk::SamplerCreateInfo::default()
            .flags(flags)
            .mag_filter(magnify)
            .min_filter(minify)
            .mipmap_mode(mip)
            .address_mode_u(address[0])
            .address_mode_v(address[1])
            .address_mode_w(address[2])
            .mip_lod_bias(f32::from_bits(bias))
            .anisotropy_enable(anisotropy)
            .max_anisotropy(f32::from_bits(maximum))
            .compare_enable(compare)
            .compare_op(operation)
            .min_lod(f32::from_bits(levels[0]))
            .max_lod(f32::from_bits(levels[1]))
            .border_color(border)
            .unnormalized_coordinates(unnormalized)
    }
}

#[cfg(test)]
#[path = "tests/sampler_key.rs"]
mod tests;
