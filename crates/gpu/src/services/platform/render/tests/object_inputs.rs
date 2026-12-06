use super::super::super::sampler_key::SamplerKey;
use super::super::scene::{INTO, SMALL, small_sampling};
use super::{sampler_info, view_info};
use crate::services::platform::resources::ViewKey;
use crate::services::renderer::{
    request::{Bound, SamplerSpec},
    textures::target_views::target_view,
};
use ash::vk::{self, Handle};

fn sampler_fields(i: vk::SamplerCreateInfo<'_>) -> [u32; 16] {
    assert!(i.p_next.is_null());
    [
        i.flags.as_raw(),
        i.mag_filter.as_raw() as u32,
        i.min_filter.as_raw() as u32,
        i.mipmap_mode.as_raw() as u32,
        i.address_mode_u.as_raw() as u32,
        i.address_mode_v.as_raw() as u32,
        i.address_mode_w.as_raw() as u32,
        i.mip_lod_bias.to_bits(),
        i.anisotropy_enable,
        i.max_anisotropy.to_bits(),
        i.compare_enable,
        i.compare_op.as_raw() as u32,
        i.min_lod.to_bits(),
        i.max_lod.to_bits(),
        i.border_color.as_raw() as u32,
        i.unnormalized_coordinates,
    ]
}

fn view_fields(i: vk::ImageViewCreateInfo<'_>) -> [u64; 13] {
    assert!(i.p_next.is_null());
    let (c, r) = (i.components, i.subresource_range);
    [
        i.flags.as_raw() as u64,
        i.image.as_raw(),
        i.view_type.as_raw() as u64,
        i.format.as_raw() as u64,
        c.r.as_raw() as u64,
        c.g.as_raw() as u64,
        c.b.as_raw() as u64,
        c.a.as_raw() as u64,
        r.aspect_mask.as_raw() as u64,
        r.base_mip_level as u64,
        r.level_count as u64,
        r.base_array_layer as u64,
        r.layer_count as u64,
    ]
}

#[test]
fn object_inputs_sampler_matches_independent_p02_fields_and_float_bits() {
    for greatest in [None, Some(8.0), Some(16.0)] {
        for bias in [0.0, -0.0, 1.25, f32::from_bits(0x7fc0_0011)] {
            for anisotropy in [None, Some(4.0), Some(32.0)] {
                let spec = SamplerSpec {
                    magnify: vk::Filter::LINEAR,
                    minify: vk::Filter::NEAREST,
                    mip: vk::SamplerMipmapMode::LINEAR,
                    address: [
                        vk::SamplerAddressMode::REPEAT,
                        vk::SamplerAddressMode::CLAMP_TO_EDGE,
                        vk::SamplerAddressMode::MIRRORED_REPEAT,
                    ],
                    levels: [-0.0, 3.5],
                    bias,
                    anisotropy,
                    border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
                };
                let expected = sampler_fields(sampler_info(&spec, greatest));
                assert_eq!(
                    sampler_fields(SamplerKey::new(&spec, greatest).info()),
                    expected
                );
            }
        }
    }
}

#[test]
fn object_inputs_views_match_independent_p02_swizzle_and_full_range() {
    let image = vk::Image::from_raw(123);
    for swapped in [false, true] {
        let request = small_sampling(INTO, swapped, false);
        let stage = request.pixel.expect("pixel");
        let Bound::Target(_, texture) = &stage.bound[0].1 else {
            panic!("target")
        };
        let key = ViewKey::new(
            vk::ImageViewType::TYPE_2D,
            vk::Format::R8G8B8A8_UNORM,
            target_view(texture, vk::Format::R8G8B8A8_UNORM)
                .expect("channels")
                .1,
            vk::ImageAspectFlags::COLOR,
            (0, vk::REMAINING_MIP_LEVELS),
            (0, vk::REMAINING_ARRAY_LAYERS),
        );
        assert_eq!(
            view_fields(key.info(image)),
            view_fields(view_info(image, swapped))
        );
    }
}

#[test]
fn object_inputs_small_sampling_requests_keep_two_bindings_and_bounded_output() {
    for swapped in [false, true] {
        for linear in [false, true] {
            let request = small_sampling(INTO, swapped, linear);
            assert_eq!(
                request.extent,
                vk::Extent2D {
                    width: SMALL,
                    height: SMALL
                }
            );
            let stage = request.pixel.expect("pixel");
            assert_eq!(stage.bound.len(), 2);
            let Bound::Sampler(spec) = &stage.bound[1].1 else {
                panic!("sampler")
            };
            let filter = if linear {
                vk::Filter::LINEAR
            } else {
                vk::Filter::NEAREST
            };
            assert_eq!((spec.magnify, spec.minify), (filter, filter));
        }
    }
}
