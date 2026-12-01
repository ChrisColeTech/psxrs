#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1` and `PSXRS_DRAW_PROGRAMS=<the title file holding the programs>`):
//! a synthetic command buffer with real GCN programs goes through `gpu::Host` (executor,
//! device renderer, present path) on physical device 1 without a window, and the frame the
//! flip presented is read back and checked texel by texel. `PSXRS_DRAW_PICTURE=<file.png>`
//! also writes that frame as a picture.

#[path = "support/scene.rs"]
mod scene;

use os::{CommandBuffer, GraphicsHost};
use scene::{HEIGHT, WIDTH};

fn picture(path: &std::path::Path, bgra: &[u8]) {
    let rgba: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|texel| [texel[2], texel[1], texel[0], 255])
        .collect();
    let file = std::fs::File::create(path).expect("picture file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&rgba).expect("picture");
}

#[test]
fn three_quads_drawn_by_guest_programs_are_presented() {
    let programs = std::env::var_os("PSXRS_DRAW_PROGRAMS");
    let (Some(_), Some(programs)) = (std::env::var_os("PSXRS_VULKAN"), programs) else {
        return;
    };
    let file = std::fs::read(programs).expect("PSXRS_DRAW_PROGRAMS names a readable file");
    let (memory, commands, surface) = scene::build(&file);
    let host = gpu::Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let events = host.submit(&[(commands, none)], &memory).expect("submit");
    assert!(events.is_empty(), "no end-of-pipe packet was sent");
    // The display buffer is tiled and guest memory holds nothing at its address: the flip
    // can only show what was rendered into it.
    host.present(Some(&surface), &memory).expect("present");
    let (width, height, bgra) = host.last_frame().expect("a presented frame");
    assert_eq!((width, height), (WIDTH, HEIGHT));
    if let Some(path) = std::env::var_os("PSXRS_DRAW_PICTURE") {
        picture(std::path::Path::new(&path), &bgra);
    }
    // Red, green, blue of the texel at clip-space (x, y), y up.
    let at = |x: f32, y: f32| {
        let column = ((x + 1.0) / 2.0 * WIDTH as f32) as usize;
        let row = ((1.0 - y) / 2.0 * HEIGHT as f32) as usize;
        let start = (row * WIDTH as usize + column) * 4;
        [bgra[start + 2], bgra[start + 1], bgra[start]]
    };
    let near = |found: [u8; 3], wanted: [u8; 3]| {
        let close = found.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 12);
        assert!(close, "{found:?} is not near {wanted:?}");
    };
    assert_eq!(
        at(-0.35, 0.0),
        [0, 0, 0],
        "between the quads nothing is drawn"
    );
    assert_eq!(
        at(0.35, 0.0),
        [0, 0, 0],
        "between the quads nothing is drawn"
    );
    assert_eq!(at(-0.5, 0.9), [0, 0, 0], "above the quads nothing is drawn");
    // The coloured quad: each corner has its vertex's colour; the centre lies on the edge
    // its two triangles share, halfway between the green and the blue vertex.
    near(at(-0.94, 0.78), [255, 0, 0]);
    near(at(-0.41, 0.78), [0, 255, 0]);
    near(at(-0.94, -0.78), [0, 0, 255]);
    near(at(-0.41, -0.78), [255, 255, 255]);
    near(at(-0.675, 0.0), [0, 128, 128]);
    // The middle quad: the colour in its constant buffer, everywhere.
    let orange = [255, (scene::ORANGE[1] * 255.0).round() as u8, 0];
    for (x, y) in [(-0.28, 0.78), (0.0, 0.0), (0.28, -0.78)] {
        near(at(x, y), orange);
    }
    // The textured quad: the texture's quadrants, sampled nearest, never its padding.
    assert_eq!(at(0.5, 0.4), [255, 0, 0], "top left quadrant");
    assert_eq!(at(0.8, 0.4), [0, 255, 0], "top right quadrant");
    assert_eq!(at(0.5, -0.4), [0, 0, 255], "bottom left quadrant");
    assert_eq!(at(0.8, -0.4), [255, 255, 0], "bottom right quadrant");
    assert_eq!(at(0.94, 0.1), [0, 255, 0], "the right edge is not padding");
}
