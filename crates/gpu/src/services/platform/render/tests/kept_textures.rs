#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): kept textures as draws bring them, on physical device 1. Run
//! these with the validation layer too: it reports an image destroyed while it's in use. The
//! texture is bound to the vertex stage, which doesn't sample it, so every picture is red.

use std::sync::Arc;

use ash::vk;

use super::super::requests::{AT, RED, SIDE, device, draw};
use super::super::{KeptTexture, RenderDevice};
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::platform::resources::Image;
use crate::services::renderer::request::{
    Bound, DrawRequest, TextureBytes, TextureKey, TextureSpec, TextureView,
};

pub(super) const A: u64 = 0x10_0000;
pub(super) const C: u64 = 0x20_0000;

/// A linear RGBA texture of SIDE x SIDE at `address`.
pub(super) fn key(address: u64) -> TextureKey {
    let third = 0xfac | 8 << 20 | 9 << 28;
    let size = (SIDE - 1) | (SIDE - 1) << 14;
    let words = [
        (address >> 8) as u32,
        10 << 20,
        size,
        third,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ];
    TextureKey {
        address,
        swizzle: 0,
        surface: Texture::from_words(words).surface().expect("a surface"),
        volume: false,
        line: false,
        format: vk::Format::R8G8B8A8_UNORM,
        biased: None,
    }
}

fn bytes(seed: u8) -> Vec<u8> {
    let length = key(A).surface.layout().expect("a layout").bytes as usize;
    (0..length)
        .map(|index| (index as u8).wrapping_mul(seed))
        .collect()
}

fn with(address: u64, bytes: TextureBytes) -> DrawRequest {
    let view = TextureView {
        kind: vk::ImageViewType::TYPE_2D,
        channels: vk::ComponentMapping::default(),
        levels: (0, 1),
        layers: (0, 1),
    };
    let key = key(address);
    let mut request = draw((AT, SIDE), RED, SIDE);
    let stamp = None;
    let texture = Bound::Texture(TextureSpec {
        key,
        view,
        bytes,
        stamp,
    });
    request.vertex.bound.push((0, texture));
    request
}

fn kept(device: &RenderDevice, address: u64) -> KeptTexture {
    device.texture_index().kept(&key(address)).expect("kept")
}

fn held(device: &RenderDevice, address: u64) -> Option<Arc<Image>> {
    device
        .texture_index()
        .kept(&key(address))
        .map(|kept| kept.image)
}

/// The image the batch's last draw holds.
fn drawn(device: &RenderDevice) -> Arc<Image> {
    let last = device.batch.draws.last().expect("a draw");
    Arc::clone(last.textures.first().expect("a texture"))
}

fn red(device: &mut RenderDevice) {
    device.finish(Flush::Wait).expect("finished");
    let found = device.read_target(AT, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    let red = RED.map(|value| value as u8 * 255);
    assert!(found.as_chunks::<4>().0.iter().all(|texel| *texel == red));
}

/// A kept texture is used as it is, and not made again; equal new bytes aren't either; changed
/// ones are, from exactly those bytes.
#[test]
fn a_kept_texture_is_never_made_again_and_a_changed_one_is() {
    let Some(mut device) = device() else { return };
    device
        .record(&with(A, TextureBytes::New(bytes(3))))
        .expect("drawn");
    let first = kept(&device, A);
    assert_eq!(first.bytes(), bytes(3));
    device
        .record(&with(A, TextureBytes::Kept(kept(&device, A))))
        .expect("drawn");
    assert!(Arc::ptr_eq(&drawn(&device), &first.image), "the kept image");
    device
        .record(&with(A, TextureBytes::New(bytes(3))))
        .expect("drawn");
    let same = held(&device, A).expect("held");
    assert!(Arc::ptr_eq(&same, &first.image), "equal bytes make nothing");
    device
        .record(&with(A, TextureBytes::New(bytes(5))))
        .expect("drawn");
    let changed = kept(&device, A);
    assert!(!Arc::ptr_eq(&changed.image, &first.image), "a new image");
    assert_eq!(changed.bytes(), bytes(5));
    red(&mut device);
}

/// Between a draw's lookup and its image, its entry may be let go, or replaced: the draw keeps
/// the image it compared with, and that one is never put back. All in one batch, which still
/// holds the old images.
#[test]
fn an_eviction_or_a_replacement_after_the_lookup() {
    let Some(mut device) = device() else { return };
    device.held.textures.limit = 1;
    device
        .record(&with(A, TextureBytes::New(bytes(3))))
        .expect("drawn");
    let looked = kept(&device, A);
    let old = Arc::clone(&looked.image);
    device
        .record(&with(C, TextureBytes::New(bytes(7))))
        .expect("drawn");
    assert!(held(&device, A).is_none(), "let go");
    device
        .record(&with(A, TextureBytes::Kept(looked)))
        .expect("drawn");
    assert!(Arc::ptr_eq(&drawn(&device), &old));
    assert!(held(&device, A).is_none(), "not put back");

    device
        .record(&with(A, TextureBytes::New(bytes(3))))
        .expect("drawn");
    let looked = kept(&device, A);
    let old = Arc::clone(&looked.image);
    device
        .record(&with(A, TextureBytes::New(bytes(9))))
        .expect("drawn");
    let newer = held(&device, A).expect("held");
    device
        .record(&with(A, TextureBytes::Kept(looked)))
        .expect("drawn");
    assert!(Arc::ptr_eq(&drawn(&device), &old));
    let still = held(&device, A).expect("held");
    assert!(Arc::ptr_eq(&still, &newer), "the newer entry stays");
    red(&mut device);
}

/// A refused draw whose kept texture has the last reference to its image: the image goes with
/// the request, and nothing that runs uses it.
#[test]
fn a_refused_draw_holding_the_last_reference() {
    refused_last_reference(false);
    refused_last_reference(true);
}

fn refused_last_reference(room: bool) {
    let Some(mut device) = device() else { return };
    device.held.textures.limit = 1;
    device
        .record(&with(A, TextureBytes::New(bytes(3))))
        .expect("drawn");
    device.finish(Flush::Wait).expect("finished");
    let looked = kept(&device, A);
    device
        .record(&with(C, TextureBytes::New(bytes(7))))
        .expect("drawn");
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(Arc::strong_count(&looked.image), 1, "only the lookup's");
    // A stale lookup can still take the shortcut after the cache has room again.
    if room {
        device.held.textures.limit = crate::constants::TEXTURE_CACHE_BYTES;
    }
    let mut refused = with(A, TextureBytes::Kept(looked));
    let texture = Texture::from_words([0, 0, 0, 0xfac, 0, 0, 0, 0]);
    refused
        .vertex
        .bound
        .push((1, Bound::Target(AT + 1, texture)));
    assert!(device.record(&refused).is_err(), "no target there");
    let Some((_, Bound::Texture(spec))) = refused.vertex.bound.first() else {
        panic!("the texture")
    };
    let TextureBytes::Kept(kept) = &spec.bytes else {
        panic!("kept")
    };
    assert_eq!(Arc::strong_count(&kept.image), 1, "the request's alone");
    drop(refused);
    device.record(&draw((AT, SIDE), RED, SIDE)).expect("drawn");
    red(&mut device);
}

#[path = "kept_texture_device.rs"]
mod kept_texture_device;
