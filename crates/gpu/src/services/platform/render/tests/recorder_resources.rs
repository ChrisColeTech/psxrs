#![allow(clippy::expect_used)]
//! CPU-only: scalar Arc payloads stand in for live objects. No Vulkan calls.
use std::sync::Arc;

use super::{DrawRequest, Map, Owners, Row, Window};
use crate::model::descriptors::Texture;
use crate::services::platform::render::requests::{AT, RED, SIDE, draw};
use crate::services::renderer::request::{
    Bound, GuestRange, SamplerSpec, TextureBytes, TextureKey, TextureSpec, TextureView,
};
use ash::vk;

fn map(counts: bool) -> Map {
    let mut w = Window::parse("0:1:1:/unused").expect("window");
    w.counts = counts;
    let mut m = Map::new(&w).expect("map");
    m.batch = 1;
    m.pass = 1;
    m
}

fn texture() -> Bound {
    let words = [
        256,
        10 << 20,
        7 | 7 << 14,
        0xfac | 8 << 20 | 9 << 28,
        7 << 13,
        0,
        0,
        0,
    ];
    Bound::Texture(TextureSpec {
        key: TextureKey {
            address: 0x10000,
            swizzle: 0,
            surface: Texture::from_words(words).surface().expect("surface"),
            volume: false,
            line: false,
            format: vk::Format::R8G8B8A8_UNORM,
            biased: None,
        },
        view: TextureView {
            kind: vk::ImageViewType::TYPE_2D,
            channels: vk::ComponentMapping::default(),
            levels: (0, 1),
            layers: (0, 1),
        },
        bytes: TextureBytes::New(Vec::new()),
        stamp: None,
    })
}

fn sampler() -> Bound {
    Bound::Sampler(SamplerSpec {
        magnify: vk::Filter::LINEAR,
        minify: vk::Filter::NEAREST,
        mip: vk::SamplerMipmapMode::NEAREST,
        address: [vk::SamplerAddressMode::CLAMP_TO_EDGE; 3],
        levels: [0.0, 1.0],
        bias: 0.0,
        anisotropy: Some(8.0),
        border: vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
    })
}

fn request() -> DrawRequest {
    let mut r = draw((AT, SIDE), RED, SIDE);
    let guest = GuestRange {
        base: 1,
        offset: 0,
        bytes: 32,
        import: 4096,
        removals: 0,
        stored: None,
        address: 1,
    };
    r.vertex.bound = vec![(0, Bound::Guest(guest)), (4, Bound::Guest(guest))];
    let p = &mut r.pixel.as_mut().expect("pixel").bound;
    p.extend((0..5).map(|i| (2 * i, texture())));
    p.extend((5..8).map(|i| (2 * i, sampler())));
    p.extend((8..13).map(|i| (2 * i, Bound::Guest(guest))));
    p.push((40, Bound::Words(Vec::new())));
    r
}

struct Held {
    images: [Arc<u8>; 5],
    views: [Arc<u8>; 6],
    samplers: [Arc<u8>; 3],
}

impl Held {
    fn new() -> Self {
        Self {
            images: std::array::from_fn(|_| Arc::new(1)),
            views: std::array::from_fn(|_| Arc::new(2)),
            samplers: std::array::from_fn(|_| Arc::new(3)),
        }
    }

    fn owners(&self) -> Owners<'_, u8, u8, u8> {
        Owners {
            pipeline: 1,
            images: &self.images,
            views: &self.views,
            samplers: &self.samplers,
            attachments: 1,
            greatest: Some(4.0),
            hazard: false,
        }
    }
}

fn next(m: &mut Map, r: &DrawRequest, owners: Owners<'_, u8, u8, u8>) -> [u64; 10] {
    m.job = [1, 2, 3];
    m.observe(4, r, true, || owners);
    m.end_job(true, u64::MAX);
    let Row('R', _, _, fields) = m.rows.last().expect("row") else {
        panic!("missing R")
    };
    *fields
}

#[test]
fn live_allocations_not_payload_or_binding_numbers_and_no_retention() {
    let (mut m, mut r, mut h) = (map(true), request(), Held::new());
    let first = next(&mut m, &r, h.owners());
    assert_eq!(first[0], 0);
    assert_eq!(&first[2..], &[124, 0, 896, 0, 0, 0, 0, 0]);
    let same = next(&mut m, &r, h.owners());
    assert_eq!(same[0], 32);
    assert_eq!(&same[5..], &[1020, 1020, 124, 1020, 0]);
    for owner in h.images.iter().chain(&h.views).chain(&h.samplers) {
        assert_eq!((Arc::strong_count(owner), Arc::weak_count(owner)), (1, 0));
    }
    // Keep both generations live, just as Batch::hold does.
    let image = std::mem::replace(&mut h.images[0], Arc::new(1));
    let view = std::mem::replace(&mut h.views[1], Arc::new(2));
    let sampler = std::mem::replace(&mut h.samplers[0], Arc::new(3));
    let p = &mut r.pixel.as_mut().expect("pixel").bound;
    if let Bound::Texture(t) = &mut p[2].1 {
        t.view.channels.r = vk::ComponentSwizzle::B;
    }
    if let Bound::Sampler(s) = &mut p[6].1 {
        s.bias = -0.0;
    }
    if let Bound::Sampler(s) = &mut p[7].1 {
        s.anisotropy = Some(16.0); // Same effective maximum.
    }
    if let Bound::Guest(g) = &mut r.vertex.bound[1].1 {
        g.removals += 1;
    }
    let changed = next(&mut m, &r, h.owners());
    assert_eq!(&changed[5..], &[748, 888, 116, 608, 2]);
    drop((image, view, sampler));
    assert!(m.end_job(true, 0));
    assert!(m.counts.as_ref().expect("counts").previous.is_none());
}

#[test]
fn no_crossing_failure_pass_discard_or_unobserved_draw() {
    let (mut m, mut r, h) = (map(true), request(), Held::new());
    let seed = |m: &mut Map, r: &DrawRequest| {
        assert_eq!(next(m, r, h.owners())[8], 0);
        assert_eq!(next(m, r, h.owners())[8], 1020);
    };
    seed(&mut m, &r);
    m.end_job(false, u64::MAX);
    seed(&mut m, &r);
    m.close(5);
    m.pass += 1;
    seed(&mut m, &r);
    m.batch(vk::CommandBuffer::null()); // Discard without E.
    m.pass = 1;
    seed(&mut m, &r);
    m.observe(4, &r, true, || h.owners()); // Direct, no job.
    assert_eq!(m.rows.last().expect("direct").3[0], 1);
    seed(&mut m, &r);
    let pixel = r.pixel.take();
    m.observe::<u8, u8, u8>(4, &r, true, || panic!("off-shape owner read"));
    r.pixel = pixel;
    seed(&mut m, &r);
}

#[path = "recorder_resources_controls.rs"]
mod controls;
