//! F5 step 0 (X9-PRESENT, "F5: remember each prepared draw"): how often a PS4 draw repeats
//! one made before. Counting only, while measuring: nothing is reused.
//!
//! A draw's **signature** is its context registers, both programs' registers and user data,
//! and its draw words. It **matches** when a draw with the same signature was made before,
//! and is **unchanged** when, besides, every byte its request bound (buffers, textures,
//! streams, indices) hashes as that draw's did. A hash only counts here; F5 itself never
//! takes equality from one.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

use super::request::{Bound, DrawRequest, TextureBytes};
use crate::constants::registers::{
    CONTEXT_BLOCK, CONTEXT_BLOCK_WORDS, PIXEL_PROGRAM, VERTEX_PROGRAM,
};
use crate::model::{Draw, Registers};

/// A program's registers and the most user data there is.
const PROGRAM_WORDS: usize = 4 + 16;
/// Signatures kept; past this the oldest frames' are let go at once.
const KEPT: usize = 1 << 16;

static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Draws, how many matched a signature made before, and how many of those were unchanged,
/// since the last call.
pub fn take_recipe_counts() -> [u64; 3] {
    COUNTS
        .each_ref()
        .map(|count| count.swap(0, Ordering::Relaxed))
}

#[derive(Default)]
pub(super) struct RecipeCount(HashMap<u64, u64>);

fn signature(registers: &Registers, draw: &Draw) -> u64 {
    let mut hasher = DefaultHasher::new();
    registers
        .run(CONTEXT_BLOCK, CONTEXT_BLOCK_WORDS)
        .hash(&mut hasher);
    for base in [VERTEX_PROGRAM, PIXEL_PROGRAM] {
        registers.run(base, PROGRAM_WORDS).hash(&mut hasher);
    }
    format!("{:?}", draw.indices).hash(&mut hasher);
    (draw.count, draw.instances).hash(&mut hasher);
    hasher.finish()
}

fn contents(request: &DrawRequest) -> u64 {
    let mut hasher = DefaultHasher::new();
    let stages = [Some(&request.vertex), request.pixel.as_ref()];
    for (_, bound) in stages.into_iter().flatten().flat_map(|stage| &stage.bound) {
        match bound {
            Bound::Storage(bytes) | Bound::Words(bytes) => bytes.hash(&mut hasher),
            Bound::Texture(texture) => match &texture.bytes {
                TextureBytes::New(bytes) => bytes.hash(&mut hasher),
                TextureBytes::Kept(kept) => kept.bytes().hash(&mut hasher),
            },
            Bound::Target(address, _) => address.hash(&mut hasher),
            Bound::Sampler(_) => {}
        }
    }
    for stream in &request.streams {
        stream.bytes.hash(&mut hasher);
    }
    if let Some((bytes, _)) = &request.indices {
        bytes.hash(&mut hasher);
    }
    hasher.finish()
}

impl RecipeCount {
    /// Counts one draw made from `registers` and `draw` into `request`.
    pub fn note(&mut self, registers: &Registers, draw: &Draw, request: &DrawRequest) {
        let (signature, contents) = (signature(registers, draw), contents(request));
        if self.0.len() >= KEPT {
            self.0.clear();
        }
        let before = self.0.insert(signature, contents);
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        if let Some(before) = before {
            COUNTS[1].fetch_add(1, Ordering::Relaxed);
            COUNTS[2].fetch_add(u64::from(before == contents), Ordering::Relaxed);
        }
    }
}
