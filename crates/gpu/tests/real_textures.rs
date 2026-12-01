#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`, `PSXRS_TEXTURE_CENSUS=<folder of titles>` and
//! `PSXRS_TEXTURE_PICTURES=<folder>`, which belongs under `target`: the pictures show the
//! titles' art): a few textures of every kind each title ships are drawn through the device
//! renderer and written as PNG files to look at: level 0 (and level 2 of a chain), each face of
//! a cube, and three depths of a volume. The time of a first use (detile and upload) and of a
//! second (read and compare) is printed.

#[path = "support/gnf.rs"]
mod gnf;
#[path = "support/texture_scene.rs"]
mod scene;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gpu::Host;
use scene::{Memory, SCREEN, SIZE, TEXTURES, draw, screen};

/// How many textures of each kind are drawn per title.
const SAMPLES: usize = 3;
/// Files larger than this are left out; so are textures too small to judge.
const LARGEST_FILE: u64 = 64 << 20;
const SMALLEST: u32 = 256;
/// Loose GNF files come first, then one container in this many.
const STRIDE: usize = 7;

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn write(path: &Path, pixels: &[[u8; 3]]) {
    let file = std::fs::File::create(path).expect("picture");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(pixels.as_flattened())
        .expect("pixels");
}

/// Draws one texture's pictures. `data` is its bytes.
fn pictures(host: &Host, entry: &gnf::Entry, data: &[u8], name: &str, folder: &Path) {
    let memory = Memory::new((TEXTURES - scene::BASE) as usize + data.len());
    memory.put(TEXTURES, data);
    let mut words = entry.words;
    words[0] = (TEXTURES >> 8) as u32;
    words[1] &= !0x3f;
    words[7] = 0;
    let texture = &entry.texture;
    let views: Vec<(String, [f32; 2])> = match texture.kind {
        11 => (0..6)
            .map(|face| (format!("face{face}"), [face as f32, 0.0]))
            .collect(),
        10 => [0.1, 0.5, 0.9]
            .map(|depth| (format!("depth{depth}"), [depth, 0.0]))
            .to_vec(),
        _ if texture.last_level >= 2 => [0.0, 2.0]
            .map(|level| (format!("level{level}"), [level, 0.0]))
            .to_vec(),
        _ => vec![("level0".to_owned(), [0.0; 2])],
    };
    for (index, (view, rest)) in views.into_iter().enumerate() {
        let first = Instant::now();
        draw(host, &memory, SCREEN, words, rest);
        let first = first.elapsed();
        if index == 0 {
            let second = Instant::now();
            draw(host, &memory, SCREEN, words, rest);
            let second = second.elapsed();
            let (width, height) = (texture.width, texture.height);
            println!(
                "{name}: {width}x{height}, {} bytes: first use {first:.2?}, second {second:.2?}",
                data.len()
            );
        }
        write(
            &folder.join(format!("{name}-{view}.png")),
            &screen(host, &memory),
        );
    }
}

#[test]
fn the_titles_textures_are_drawn() {
    let variable = std::env::var_os;
    let (Some(_), Some(titles), Some(folder)) = (
        variable("PSXRS_VULKAN"),
        variable("PSXRS_TEXTURE_CENSUS"),
        variable("PSXRS_TEXTURE_PICTURES"),
    ) else {
        return;
    };
    let folder = PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("output folder");
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let mut drawn = 0;
    let titles = std::fs::read_dir(titles).expect("titles").flatten();
    for title in titles.filter(|entry| entry.path().is_dir()) {
        let name = title.file_name().to_string_lossy().into_owned();
        let id = name.split(['[', ']']).nth(1).unwrap_or("title").to_owned();
        let mut paths = Vec::new();
        files(&title.path(), &mut paths);
        paths.sort();
        let named = |path: &PathBuf, wanted: &str| path.extension().is_some_and(|e| e == wanted);
        let loose = paths.iter().filter(|path| named(path, "gnf"));
        let packed = paths.iter().filter(|path| named(path, "cat"));
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for path in loose.chain(packed.step_by(STRIDE)) {
            if std::fs::metadata(path).map_or(0, |data| data.len()) > LARGEST_FILE {
                continue;
            }
            let bytes = std::fs::read(path).expect("file");
            let hits = bytes.windows(4).enumerate();
            let hits = hits.filter(|(_, found)| *found == gnf::MAGIC);
            for at in hits.map(|(at, _)| at) {
                let Some(found) = gnf::read(&bytes[at..]) else {
                    continue;
                };
                for (index, entry) in found.entries.iter().enumerate() {
                    let texture = &entry.texture;
                    let small = texture.kind != 10 && texture.width.min(texture.height) < SMALLEST;
                    let place = if at == 0 { "loose" } else { "packed" };
                    let kind = format!(
                        "{place}-m{}-d{}-n{}-t{}-l{}",
                        texture.tile_mode,
                        texture.data_format,
                        texture.number_format,
                        texture.kind,
                        u32::from(texture.last_level > 0)
                    );
                    let start = at + found.header + entry.offset as usize;
                    let data = bytes.get(start..start + entry.bytes as usize);
                    let (Some(data), false) = (data, small) else {
                        continue;
                    };
                    let count = counts.entry(kind.clone()).or_default();
                    // One texture of a file, so that the samples differ.
                    let repeated = index > 0 && found.entries.len() > 4 && texture.kind == 9;
                    if *count >= SAMPLES || repeated {
                        continue;
                    }
                    *count += 1;
                    let name = format!("{id}-{kind}-{count}");
                    println!("{name}: {}+{at:#x} entry {index}", path.display());
                    pictures(&host, entry, data, &name, &folder);
                    drawn += 1;
                }
            }
        }
    }
    println!("{drawn} textures drawn");
    assert!(drawn > 0, "no texture was found");
}
