use super::ViewKey;
use ash::vk::{self, Handle};
use std::collections::HashSet;

fn key() -> ViewKey {
    ViewKey::new(
        vk::ImageViewType::TYPE_2D,
        vk::Format::R8G8B8A8_UNORM,
        vk::ComponentMapping::default(),
        vk::ImageAspectFlags::COLOR,
        (0, 1),
        (0, 1),
    )
}
fn emitted(key: ViewKey) -> Vec<u32> {
    let image = vk::Image::from_raw(9);
    let info = key.info(image);
    assert_eq!(info.image, image);
    assert!(info.p_next.is_null());
    let c = info.components;
    let r = info.subresource_range;
    vec![
        info.flags.as_raw(),
        info.view_type.as_raw() as u32,
        info.format.as_raw() as u32,
        c.r.as_raw() as u32,
        c.g.as_raw() as u32,
        c.b.as_raw() as u32,
        c.a.as_raw() as u32,
        r.aspect_mask.as_raw(),
        r.base_mip_level,
        r.level_count,
        r.base_array_layer,
        r.layer_count,
    ]
}

#[test]
fn view_key_every_creation_field_changes_equality_and_emission() {
    let key = key();
    let mut variants = Vec::new();
    let mut add = |change: fn(&mut ViewKey)| {
        let mut other = key;
        change(&mut other);
        variants.push(other);
    };
    add(|k| k.flags = vk::ImageViewCreateFlags::from_raw(1));
    add(|k| k.kind = vk::ImageViewType::TYPE_2D_ARRAY);
    add(|k| k.format = vk::Format::R8G8B8A8_SRGB);
    add(|k| k.channels[0] = vk::ComponentSwizzle::R);
    add(|k| k.channels[1] = vk::ComponentSwizzle::G);
    add(|k| k.channels[2] = vk::ComponentSwizzle::B);
    add(|k| k.channels[3] = vk::ComponentSwizzle::A);
    add(|k| k.aspect = vk::ImageAspectFlags::DEPTH);
    add(|k| k.levels[0] = 1);
    add(|k| k.levels[1] = 2);
    add(|k| k.layers[0] = 1);
    add(|k| k.layers[1] = 2);
    let mut keys = HashSet::from([key]);
    let mut infos = HashSet::from([emitted(key)]);
    for other in variants {
        assert!(keys.insert(other));
        assert!(infos.insert(emitted(other)));
    }
    assert_eq!(keys.len(), 13);
}
