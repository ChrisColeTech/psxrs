//! P07b in the window fixture: a present is one queue submission whether the retained image is
//! filled from a render target or from staged bytes, and every retained read-back is the
//! frame just presented, byte for byte (no stale capture).
use std::sync::Arc;

use ash::vk;

use super::super::{Context, DisplayFormat, Presenter, SurfaceShape};
use crate::services::platform::resources::{HostBuffer, Image, layers};

const SIZE: u32 = 64;

fn pattern(frame: u32) -> Vec<u8> {
    (0..SIZE * SIZE * 4)
        .map(|at| (at.wrapping_mul(7) ^ frame.wrapping_mul(131)) as u8)
        .collect()
}

/// A render target of known bytes: written through a staging buffer, as a draw would leave it.
fn target(context: &Arc<Context>, presenter: &mut Presenter, bytes: &[u8]) -> Image {
    let extent = vk::Extent2D {
        width: SIZE,
        height: SIZE,
    };
    let usage = vk::ImageUsageFlags::TRANSFER_SRC
        | vk::ImageUsageFlags::TRANSFER_DST
        | vk::ImageUsageFlags::COLOR_ATTACHMENT;
    let color = vk::ImageAspectFlags::COLOR;
    let format = vk::Format::B8G8R8A8_UNORM;
    let mut image = Image::create(context, format, extent, usage, color).expect("target");
    let mut staging = HostBuffer::create(
        context,
        bytes.len() as u64,
        vk::BufferUsageFlags::TRANSFER_SRC,
    )
    .expect("staging");
    staging.bytes_mut().copy_from_slice(bytes);
    let device = context.device.clone();
    presenter
        .commands
        .run(None, None, |buffer| {
            let writing = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
            image.transition(buffer, writing);
            let region = [vk::BufferImageCopy::default()
                .image_subresource(layers(color))
                .image_extent(image.extent.into())];
            // SAFETY: the buffer holds the whole image's texels; the image is being written.
            unsafe {
                device.cmd_copy_buffer_to_image(
                    buffer,
                    staging.buffer,
                    image.image,
                    writing,
                    &region,
                )
            };
            Ok(())
        })
        .expect("target fill");
    image
}

/// What Tetris registers: `0x8000_0000_0000_0000`, B, G, R, A bytes, sRGB.
fn shape() -> SurfaceShape {
    SurfaceShape {
        width: SIZE,
        height: SIZE,
        pitch: SIZE,
        format: DisplayFormat::Bgra8Srgb,
    }
}

/// G35: a unorm target (the only colour targets PS5 draws take) shown through an sRGB display
/// buffer. The display scans the stored bytes out as sRGB-encoded values, so the window must
/// show them as they are: mid grey stays 0x80, where a conversion would make it 0x37 or 0xbc.
/// The caller captures the window.
pub(super) fn grey(context: &Arc<Context>, presenter: &mut Presenter) {
    let bytes = [0x80, 0x80, 0x80, 0xff].repeat((SIZE * SIZE) as usize);
    let mut rendered = target(context, presenter, &bytes);
    presenter
        .present_image(&mut rendered, 0, shape())
        .expect("grey present");
}

pub(super) fn check(context: &Arc<Context>, presenter: &mut Presenter, frames: u32) -> u64 {
    let shape = shape();
    for frame in 0..frames {
        let bytes = pattern(frame);
        let mut rendered = target(context, presenter, &bytes);
        let before = presenter.commands.submissions();
        presenter
            .present_image(&mut rendered, 0, shape)
            .expect("target present");
        assert_eq!(
            presenter.commands.submissions() - before,
            1,
            "target copy+blit"
        );
        let (_, retained) = presenter.last_surface().expect("read back").expect("frame");
        assert!(
            retained == bytes,
            "retained target frame {frame} is not byte-equal"
        );
        let before = presenter.commands.submissions();
        let staged = pattern(frame + frames);
        presenter
            .present_surface(shape, |out| {
                out.copy_from_slice(&staged);
                Ok(())
            })
            .expect("surface present");
        assert_eq!(presenter.commands.submissions() - before, 1, "upload+blit");
    }
    println!("P07b: {frames} target and {frames} surface presents, 1 submit each, byte-equal");
    u64::from(frames) * 2
}
