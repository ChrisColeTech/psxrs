#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): what was rendered into a display buffer is shown from the device,
//! on physical device 1, through `gpu::Host`. (One test: the phase counts are the process's.)

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use gpu::model::descriptors::Texture;
use os::GraphicsHost;
use scene::{Memory, SCREEN, SIZE, TEXTURES, draw, tile};

fn phase(name: &str) -> impl Fn(&(&'static str, u64, std::time::Duration)) -> bool {
    move |(found, _, _)| *found == name
}

/// A display buffer smaller than its target shows the target's top left, with the buffer's own
/// channel order and with nothing read back; only asking for the frame reads it back. A buffer
/// larger than its target is refused by name.
#[test]
fn a_flip_of_a_target_reads_nothing_back() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory::new(0x50_0000);
    let third = 0xfac | 13 << 20 | 9 << 28;
    let edge = SIZE - 1;
    let words = [
        (TEXTURES >> 8) as u32,
        10 << 20,
        edge | edge << 14,
        third,
        edge << 13,
        0,
        0,
        0,
    ];
    let surface = Texture::from_words(words).surface().expect("surface");
    let color = |x: u32, y: u32| [x as u8, y as u8, (x / 256 + y / 256 * 4 + 100) as u8];
    tile(&memory, TEXTURES, &surface, &|_, x, y, _| {
        let [r, g, b] = color(x, y);
        vec![r, g, b, 255]
    });
    draw(&host, &memory, SCREEN, words, [0.0; 2]);
    let (width, height) = (1000, 600);
    // (the display's pixel format, whether its channels are red first: the target is blue first)
    for (pixel_format, red_first) in [(0x8000_0000, false), (0x8000_2200, true)] {
        let display = os::Surface {
            address: SCREEN,
            width,
            height,
            pitch: 1024,
            pixel_format,
            tiled: true,
        };
        gpu::take_phases();
        for _ in 0..3 {
            host.present(Some(&display), &memory).expect("present");
        }
        let taken = gpu::take_phases();
        let count = |name| taken.iter().find(|found| phase(name)(found)).map(|p| p.1);
        assert_eq!((count("read-back"), count("present")), (Some(0), Some(3)));
        let (found_width, found_height, bgra) = host.last_frame().expect("a frame");
        assert_eq!((found_width, found_height), (width, height));
        assert_eq!(bgra.len() as u32, width * height * 4);
        for (index, texel) in (0..).zip(bgra.as_chunks::<4>().0) {
            let (x, y) = (index % width, index / width);
            let [r, g, b] = color(x, y);
            let wanted = if red_first { [r, g, b] } else { [b, g, r] };
            assert_eq!(texel[..3], wanted, "({x}, {y}) of {pixel_format:#x}");
        }
        let read = gpu::take_phases();
        assert!(
            read.iter()
                .any(|found| phase("read-back")(found) && found.1 == 1)
        );
    }
    let large = os::Surface {
        address: SCREEN,
        width: SIZE + 8,
        height,
        pitch: SIZE + 8,
        pixel_format: 0x8000_0000,
        tiled: true,
    };
    let error = host.present(Some(&large), &memory).expect_err("too large");
    assert!(
        error.to_string().contains("larger than the target"),
        "{error}"
    );
}
