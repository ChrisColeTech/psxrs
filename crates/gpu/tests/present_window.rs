#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): presents a known surface, linear and then tiled, through
//! `gpu::Host` on physical device 1. With `PSXRS_FRONT_WINDOW=<hex handle>` (a `psxrs-build show` window) the frames
//! appear inside that window for `PSXRS_PRESENT_SECONDS`, to be captured from outside; with
//! `PSXRS_X6_FRAME_DUMP=<folder>` the first flip is also written as a PNG and checked here.

use std::time::{Duration, Instant};

use gpu::model::tiling::{Surface as Surface2d, TileMode};
use os::{GraphicsHost, GuestAccess, RegistryError, Surface};

const BASE: u64 = 0x10_0000;
const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const PITCH: u32 = 352;

struct Memory(Vec<u8>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = (address - BASE) as usize;
        let source = self
            .0
            .get(start..start + bytes.len())
            .ok_or_else(|| RegistryError::new("test memory", "read", "outside the surface"))?;
        bytes.copy_from_slice(source);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test memory", "write", "read-only"))
    }
}

/// Four quadrants in B, G, R, A byte order: red, green, blue, white; padding texels magenta.
fn surface_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..PITCH {
            let texel = match (x >= WIDTH, x < WIDTH / 2, y < HEIGHT / 2) {
                (true, _, _) => [255, 0, 255, 255],
                (_, true, true) => [0, 0, 255, 255],
                (_, false, true) => [0, 255, 0, 255],
                (_, true, false) => [255, 0, 0, 255],
                (_, false, false) => [255, 255, 255, 255],
            };
            bytes.extend_from_slice(&texel);
        }
    }
    bytes
}

/// The same texels in the 2D display mode (10): rows of 384 texels, 192 of them.
fn tiled_bytes() -> Vec<u8> {
    let surface = Surface2d {
        mode: TileMode::from_index(10).expect("mode"),
        element_bytes: 4,
        block: 1,
        width: WIDTH,
        height: HEIGHT,
        pitch: PITCH,
        depth: 1,
        layers: 1,
        levels: 1,
        padded: false,
    };
    let layout = surface.layout().expect("layout");
    assert_eq!(layout.bytes, 384 * 192 * 4, "whole macro tiles");
    let (linear, mut tiled) = (surface_bytes(), vec![0x55; layout.bytes as usize]);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let offset = surface.element_offset(&layout.levels[0], [x, y, 0], 0);
            let (from, to) = (((y * PITCH + x) * 4) as usize, offset as usize);
            tiled[to..to + 4].copy_from_slice(&linear[from..from + 4]);
        }
    }
    tiled
}

#[test]
fn surfaces_are_presented_linear_and_tiled() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let window = std::env::var("PSXRS_FRONT_WINDOW")
        .ok()
        .map(|text| isize::from_str_radix(&text, 16).expect("window handle"));
    let frame_dump = std::env::var_os("PSXRS_X6_FRAME_DUMP").map(std::path::PathBuf::from);
    let host = gpu::Host::create(gpu::HostOptions {
        window,
        frame_dump: frame_dump.clone(),
        pipeline_cache: None,
        ps4: false,
    })
    .expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory(surface_bytes());
    let surface = Surface {
        address: BASE,
        width: WIDTH,
        height: HEIGHT,
        pitch: PITCH,
        pixel_format: 0x8000_0000,
        tiled: false,
    };
    host.register_surface(&surface).expect("register");
    let seconds = std::env::var("PSXRS_PRESENT_SECONDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(0);
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut flips = 0u32;
    loop {
        host.present(Some(&surface), &memory).expect("present");
        flips += 1;
        if Instant::now() >= until {
            break;
        }
    }
    println!("flips: {flips}");
    let tiled = Surface {
        tiled: true,
        ..surface
    };
    // The same picture tiled: what nothing was rendered into is shown detiled.
    host.present(Some(&tiled), &Memory(tiled_bytes()))
        .expect("a tiled picture");
    let (width, height, bgra) = host.last_frame().expect("a frame");
    assert_eq!((width, height), (WIDTH, HEIGHT));
    let linear = surface_bytes();
    for (y, row) in bgra.chunks(WIDTH as usize * 4).enumerate() {
        let start = y * PITCH as usize * 4;
        assert_eq!(row, &linear[start..start + row.len()], "row {y}");
    }
    if let Some(folder) = frame_dump {
        let file = std::fs::File::open(folder.join("flip-0000.png")).expect("dump");
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("png");
        let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
        let info = reader.next_frame(&mut pixels).expect("frame");
        assert_eq!((info.width, info.height), (WIDTH, HEIGHT));
        let at = |x: u32, y: u32| {
            let start = ((y * WIDTH + x) * 4) as usize;
            [pixels[start], pixels[start + 1], pixels[start + 2]]
        };
        assert_eq!(at(10, 10), [255, 0, 0], "top left is red");
        assert_eq!(
            at(WIDTH - 1, 10),
            [0, 255, 0],
            "top right is green, not padding"
        );
        assert_eq!(at(10, HEIGHT - 1), [0, 0, 255]);
        assert_eq!(at(WIDTH - 1, HEIGHT - 1), [255, 255, 255]);
    }
}
