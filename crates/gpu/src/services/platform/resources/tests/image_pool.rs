//! An image is kept when its last owner lets it go and given to the next image made the
//! same way, and only to that one (`image_pool.rs`).

use ash::vk::{self, Handle};

use super::{ImageKey, ImagePool, KEPT_BYTES, KEPT_IMAGES, KeptImage};

const COLOR: (vk::ImageViewType, vk::ImageAspectFlags) =
    (vk::ImageViewType::TYPE_2D, vk::ImageAspectFlags::COLOR);

fn info(format: vk::Format, width: u32) -> vk::ImageCreateInfo<'static> {
    vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D {
            width,
            height: 1080,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST)
}

fn kept(raw: u64, bytes: u64) -> KeptImage {
    KeptImage {
        image: vk::Image::from_raw(raw),
        memory: vk::DeviceMemory::from_raw(raw),
        view: vk::ImageView::from_raw(raw),
        bytes,
        memory_type: 1,
    }
}

fn key(format: vk::Format, width: u32) -> ImageKey {
    ImageKey::of(&info(format, width), COLOR, &[]).expect("a key")
}

#[test]
fn a_kept_image_goes_once_to_an_image_made_the_same_way() {
    let pool = ImagePool::default();
    let half = vk::Format::R16G16B16A16_SFLOAT;
    assert_eq!(pool.give(key(half, 1920), kept(7, 0x100_0000)), None);
    // Another format, size, usage, view or list of view formats is another image.
    assert_eq!(pool.take(&key(vk::Format::R8G8B8A8_UNORM, 1920)), None);
    assert_eq!(pool.take(&key(half, 1904)), None);
    let stored = info(half, 1920).usage(vk::ImageUsageFlags::STORAGE);
    assert_eq!(
        pool.take(&ImageKey::of(&stored, COLOR, &[]).expect("a key")),
        None
    );
    let depth = (vk::ImageViewType::TYPE_2D, vk::ImageAspectFlags::DEPTH);
    let other = ImageKey::of(&info(half, 1920), depth, &[]).expect("a key");
    assert_eq!(pool.take(&other), None);
    let listed = ImageKey::of(&info(half, 1920), COLOR, &[half]).expect("a key");
    assert_eq!(pool.take(&listed), None);
    assert_eq!(pool.take(&key(half, 1920)), Some(kept(7, 0x100_0000)));
    assert_eq!(pool.take(&key(half, 1920)), None);
}

#[test]
fn a_multisampled_or_linear_image_has_no_key() {
    let format = vk::Format::R8G8B8A8_UNORM;
    let many = info(format, 64).samples(vk::SampleCountFlags::TYPE_4);
    assert!(ImageKey::of(&many, COLOR, &[]).is_none());
    let linear = info(format, 64).tiling(vk::ImageTiling::LINEAR);
    assert!(ImageKey::of(&linear, COLOR, &[]).is_none());
}

#[test]
fn what_the_pool_has_no_room_for_is_given_back_and_draining_empties_it() {
    let format = vk::Format::R8G8B8A8_UNORM;
    let pool = ImagePool::default();
    assert_eq!(pool.give(key(format, 1), kept(1, KEPT_BYTES)), None);
    assert_eq!(
        pool.give(key(format, 2), kept(2, 4096)),
        Some(kept(2, 4096))
    );
    assert_eq!(pool.drain(), [kept(1, KEPT_BYTES)]);
    assert!(pool.drain().is_empty());
    for raw in 0..KEPT_IMAGES as u64 {
        assert_eq!(pool.give(key(format, 1), kept(raw + 1, 4096)), None);
    }
    assert_eq!(
        pool.give(key(format, 1), kept(999, 4096)),
        Some(kept(999, 4096))
    );
}
