#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): several hundred scenes from fixed seeds on physical device 1,
//! through `gpu::Host`. Every pixel of each scene submitted whole must be the same as with one
//! submit for each draw, which finishes each draw before the next.
//!
//! `PSXRS_BATCH_PIXELS_OUT=<file>` also writes every pixel, and `PSXRS_BATCH_PIXELS_IN=<file>`
//! compares them with such a file, so this code can be compared with an older commit's.

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};

use batch::{COLORS, Random, SIDE, memory, pixels, steps, submit};
use gpu::{Host, HostOptions};

const SCENES: u64 = 300;
const DRAWS: u32 = 40;

/// The scene's pixels, with this many steps in each submit.
fn run(host: &Host, seed: u64, together: usize) -> Vec<u8> {
    let mut random = Random(seed);
    let memory = memory(&mut random);
    let steps = steps(&mut random, DRAWS, true);
    for steps in steps.chunks(together) {
        submit(host, &memory, steps).expect("submit");
    }
    pixels(host, &memory)
}

#[test]
fn scenes_are_the_same_together_and_one_draw_at_a_time() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let [apart, together] = [(); 2].map(|()| Host::create(HostOptions::default()).expect("host"));
    println!("graphics: {}", together.describe().expect("describe"));
    let file = |name| std::env::var_os(name);
    let mut out = file("PSXRS_BATCH_PIXELS_OUT")
        .map(|path| BufWriter::new(File::create(path).expect("the output file")));
    let mut old = file("PSXRS_BATCH_PIXELS_IN")
        .map(|path| BufReader::new(File::open(path).expect("the input file")));
    let mut distinct = std::collections::HashSet::new();
    for seed in 0..SCENES {
        let found = run(&together, seed, usize::MAX);
        assert_eq!(found.len() as u32, COLORS * SIDE * SIDE * 4, "seed {seed}");
        assert!(found == run(&apart, seed, 1), "seed {seed}: not as apart");
        if let Some(out) = &mut out {
            out.write_all(&found).expect("written");
        }
        if let Some(old) = &mut old {
            let mut held = vec![0; found.len()];
            old.read_exact(&mut held).expect("the old pixels");
            assert!(found == held, "seed {seed}: not the old code's pixels");
        }
        distinct.insert(found);
    }
    if let Some(mut out) = out {
        out.flush().expect("written");
    }
    if let Some(mut old) = old {
        assert_eq!(old.read(&mut [0]).expect("the end"), 0, "more old pixels");
    }
    assert_eq!(distinct.len() as u64, SCENES, "two seeds gave one picture");
}
