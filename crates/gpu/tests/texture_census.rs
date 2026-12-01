#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_TEXTURE_CENSUS=<folder of titles>`): counts the textures in every title's
//! files. Each file is read whole and every GNF header in it counts, whether the file is one
//! or only holds it. Every data size must be the one the surface layout gives. With
//! `PSXRS_EVIDENCE=1` the table is also written to `docs/waves/evidence/`.

#[path = "support/gnf.rs"]
mod gnf;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};

const CHUNK: usize = 16 << 20;
const EVIDENCE: &str = "../../docs/waves/evidence/tile-census-20261201.txt";

/// How many textures are of one kind, and the smallest and largest width and height.
struct Kind {
    count: u64,
    smallest: (u32, u32),
    largest: (u32, u32),
}

#[derive(Default)]
struct Title {
    files: u64,
    bytes: u64,
    /// By file extension: files, bytes, and how many of them hold a GNF.
    extensions: BTreeMap<String, (u64, u64, u64)>,
    kinds: BTreeMap<String, Kind>,
    textures: u64,
    wrong_sizes: Vec<String>,
}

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

impl Title {
    fn count(&mut self, gnf: &gnf::Gnf, at: &str, embedded: bool) {
        for entry in &gnf.entries {
            let texture = &entry.texture;
            let layers = texture.last_layer + 1 - texture.base_layer;
            let place = if embedded { "packed" } else { "loose" };
            let kind = format!(
                "tile mode {:2}  data format {:2}  number format {}  type {:2}  levels {:2}  \
                 depth {:3}  layers {}  padded {:5}  selects {:?}  {place}",
                texture.tile_mode,
                texture.data_format,
                texture.number_format,
                texture.kind,
                texture.last_level + 1,
                texture.depth,
                layers,
                texture.padded,
                texture.channels
            );
            let size = (texture.width, texture.height);
            let kind = self.kinds.entry(kind).or_insert(Kind {
                count: 0,
                smallest: size,
                largest: size,
            });
            kind.count += 1;
            kind.smallest = kind.smallest.min(size);
            kind.largest = kind.largest.max(size);
            self.textures += 1;
            let layout = texture.surface().and_then(|surface| surface.layout());
            match layout {
                Ok(layout) if layout.bytes == entry.bytes => {}
                other => self.wrong_sizes.push(format!(
                    "{at}: {:x?} says {} bytes, the layout {other:?}",
                    entry.words, entry.bytes
                )),
            }
        }
    }

    fn read(&mut self, path: &Path) {
        let mut file = std::fs::File::open(path).expect("file");
        let mut held: Vec<u8> = Vec::new();
        let (mut start, mut found) = (0u64, false);
        loop {
            let before = held.len();
            let mut more = file.by_ref().take(CHUNK as u64);
            let count = more.read_to_end(&mut held).expect("bytes");
            self.bytes += count as u64;
            // A header that could run past these bytes is left for the next round.
            let last = count < CHUNK;
            let end = held.len().saturating_sub(gnf::LARGEST_HEADER);
            let end = if last { held.len() } else { end };
            let hits = held[..end].windows(4).enumerate();
            for (at, _) in hits.filter(|(_, bytes)| *bytes == gnf::MAGIC) {
                if let Some(gnf) = gnf::read(&held[at..]) {
                    let place = start + at as u64;
                    self.count(&gnf, &format!("{}+{place:#x}", path.display()), place != 0);
                    found = true;
                }
            }
            if last {
                break;
            }
            let keep = end.saturating_sub(3);
            assert!(keep > 0 && held.len() > before, "the window moves on");
            held.drain(..keep);
            start += keep as u64;
        }
        self.files += 1;
        let name = path.extension().unwrap_or_default().to_string_lossy();
        let kind = self.extensions.entry(name.to_lowercase()).or_default();
        kind.0 += 1;
        kind.1 += std::fs::metadata(path).map_or(0, |data| data.len());
        kind.2 += u64::from(found);
    }

    fn report(&self, name: &str, text: &mut String) {
        let (files, gigabytes) = (self.files, self.bytes as f64 / 1e9);
        let (textures, wrong) = (self.textures, self.wrong_sizes.len());
        writeln!(text, "\n== {name}").expect("text");
        writeln!(
            text,
            "{files} files, {gigabytes:.1} GB read; {textures} T#s in GNF headers; \
             {wrong} data sizes differ from the layout"
        )
        .expect("text");
        for (name, kind) in &self.kinds {
            let (count, low, high) = (kind.count, kind.smallest, kind.largest);
            writeln!(text, "{count:6}  {name}  {low:?} to {high:?}").expect("text");
        }
        writeln!(text, "files by extension: files, MB, files holding a GNF").expect("text");
        for (name, (files, bytes, holding)) in &self.extensions {
            if *bytes > 10_000_000 || *holding > 0 {
                let megabytes = bytes / 1_000_000;
                writeln!(text, "  .{name}: {files}, {megabytes}, {holding}").expect("text");
            }
        }
    }
}

#[test]
fn the_titles_textures_are_counted() {
    let Some(folder) = std::env::var_os("PSXRS_TEXTURE_CENSUS") else {
        return;
    };
    let mut text = String::from("The titles' textures, from the GNF headers in their files\n");
    let mut wrong = Vec::new();
    let titles = std::fs::read_dir(folder).expect("titles").flatten();
    for title in titles.filter(|entry| entry.path().is_dir()) {
        let mut paths = Vec::new();
        files(&title.path(), &mut paths);
        // A package is a container of its own: it is counted, not read.
        let (packages, paths): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| {
            let mut magic = [0u8; 4];
            let mut file = std::fs::File::open(path).expect("file");
            file.read_exact(&mut magic).is_ok() && &magic == b"\x7fCNT"
        });
        let mut counted = Title::default();
        for path in &paths {
            counted.read(path);
        }
        counted.report(&title.file_name().to_string_lossy(), &mut text);
        let packages = packages.len();
        writeln!(text, "packages (\\x7fCNT) not read: {packages}").expect("text");
        wrong.append(&mut counted.wrong_sizes);
    }
    println!("{text}");
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        std::fs::write(EVIDENCE, &text).expect("evidence");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
