use super::{SamplerKey, SamplerSpec};
use ash::vk;
use std::collections::HashSet;

fn spec() -> SamplerSpec {
    SamplerSpec {
        magnify: vk::Filter::NEAREST,
        minify: vk::Filter::NEAREST,
        mip: vk::SamplerMipmapMode::NEAREST,
        address: [vk::SamplerAddressMode::CLAMP_TO_EDGE; 3],
        levels: [0.0, 4.0],
        bias: 0.0,
        anisotropy: Some(4.0),
        border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
    }
}
fn emitted(key: SamplerKey) -> Vec<u32> {
    let info = key.info();
    assert!(info.p_next.is_null());
    vec![
        info.flags.as_raw(),
        info.mag_filter.as_raw() as u32,
        info.min_filter.as_raw() as u32,
        info.mipmap_mode.as_raw() as u32,
        info.address_mode_u.as_raw() as u32,
        info.address_mode_v.as_raw() as u32,
        info.address_mode_w.as_raw() as u32,
        info.mip_lod_bias.to_bits(),
        info.anisotropy_enable,
        info.max_anisotropy.to_bits(),
        info.compare_enable,
        info.compare_op.as_raw() as u32,
        info.min_lod.to_bits(),
        info.max_lod.to_bits(),
        info.border_color.as_raw() as u32,
        info.unnormalized_coordinates,
    ]
}

#[test]
fn sampler_key_every_creation_field_changes_equality_and_emission() {
    let key = SamplerKey::new(&spec(), Some(16.0));
    let mut variants = Vec::new();
    let mut add = |change: fn(&mut SamplerKey)| {
        let mut other = key;
        change(&mut other);
        variants.push(other);
    };
    add(|k| k.flags = vk::SamplerCreateFlags::from_raw(1));
    add(|k| k.magnify = vk::Filter::LINEAR);
    add(|k| k.minify = vk::Filter::LINEAR);
    add(|k| k.mip = vk::SamplerMipmapMode::LINEAR);
    add(|k| k.address[0] = vk::SamplerAddressMode::REPEAT);
    add(|k| k.address[1] = vk::SamplerAddressMode::REPEAT);
    add(|k| k.address[2] = vk::SamplerAddressMode::REPEAT);
    add(|k| k.bias = 1f32.to_bits());
    add(|k| k.anisotropy = false);
    add(|k| k.maximum = 8f32.to_bits());
    add(|k| k.compare = true);
    add(|k| k.operation = vk::CompareOp::LESS);
    add(|k| k.levels[0] = 1f32.to_bits());
    add(|k| k.levels[1] = 5f32.to_bits());
    add(|k| k.border = vk::BorderColor::FLOAT_OPAQUE_WHITE);
    add(|k| k.unnormalized = true);
    let mut keys = HashSet::from([key]);
    let mut inputs = HashSet::from([emitted(key)]);
    for other in variants {
        assert!(keys.insert(other));
        assert!(inputs.insert(emitted(other)));
    }
    assert_eq!(keys.len(), 17);
}

#[test]
fn sampler_key_float_bits_preserve_nan_payloads_and_signed_zero() {
    let key = SamplerKey::new(&spec(), Some(16.0));
    for field in 0..4 {
        let mut keys = HashSet::new();
        let mut infos = HashSet::new();
        for bits in [0, 0x8000_0000, 0x7fc0_0001, 0x7fc0_0002] {
            let mut other = key;
            match field {
                0 => other.bias = bits,
                1 => other.maximum = bits,
                2 => other.levels[0] = bits,
                _ => other.levels[1] = bits,
            }
            assert!(keys.insert(other));
            assert!(infos.insert(emitted(other)));
        }
    }
}

#[test]
fn sampler_key_uses_the_same_effective_device_clamp_as_before() {
    let mut first = spec();
    first.anisotropy = Some(32.0);
    let mut second = first;
    second.anisotropy = Some(64.0);
    let key = SamplerKey::new(&first, Some(16.0));
    assert_eq!(key, SamplerKey::new(&second, Some(16.0)));
    assert_eq!(key.maximum, 16f32.to_bits());
    assert_ne!(key, SamplerKey::new(&first, Some(8.0)));
    let disabled = SamplerKey::new(&first, None);
    assert!(!disabled.anisotropy);
    assert_eq!(disabled.maximum, 1f32.to_bits());
    // min's NaN handling is unchanged: these input NaNs emit the same finite device cap.
    first.anisotropy = Some(f32::from_bits(0x7fc0_0011));
    assert_eq!(SamplerKey::new(&first, Some(16.0)), key);
}
