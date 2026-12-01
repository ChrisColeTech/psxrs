//! Opt-in: what a translated effect computes against the same effect's GL source, which the
//! title also ships. Set `PSXRS_GFX10_TITLE` to the extracted title folder.
//!
//! The source is read when the test runs and is not in the repository. The formula below was
//! written from it, and a hash of its fragment stage ties the two together.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::path::Path;

use gfx10_support::compare::Program;
use gfx10_support::title;
use gfx10_support::world::{World, same};
use gfx10_support::{half_to_float, half_toward_zero};
use shader::{ExportTarget, WordPath};

/// Both effects have this fragment stage: the texel at the first input, times the second
/// input, for each channel.
const TEXEL_TIMES_COLOR: u64 = 0x8635_d4f2_a002_5e09;
const EFFECTS: [&str; 2] = ["sprite.shader", "sprite_saturation.shader"];
const WORLDS: u64 = 5_000;
const RIFF_HEADER: usize = 12;
const CHUNK_HEADER: usize = 8;

/// The hash of the fragment stage in the effect's desktop GL chunk, without its white space.
fn fragment_stage(path: &Path) -> u64 {
    let file = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut at = RIFF_HEADER;
    while let Some(header) = file.get(at..at + CHUNK_HEADER) {
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let start = at + CHUNK_HEADER;
        if &header[..4] == b"gl43" {
            let text = String::from_utf8_lossy(&file[start..start + length]);
            let (_, fragment) = text.rsplit_once("#version").expect("a fragment stage");
            let code = fragment.bytes().filter(u8::is_ascii_graphic);
            return code.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            });
        }
        at = start + length + length % 2;
    }
    panic!("{}: no gl43 chunk", path.display());
}

/// An attribute channel at this pixel, as `v_interp_p1_f32` and `v_interp_p2_f32` add it up.
fn attribute(world: &World, index: u8, channel: u8) -> f32 {
    let [origin, along, across] = world.plane(index, channel);
    world.weights[1] * across + (world.weights[0] * along + origin)
}

/// The colour the GL source gives, as a 16-bit float target stores it. The PS5 program's
/// first input is the coordinate and its second the colour, as in the GL source. Its T# is in
/// user words 0 to 7 and its S# in 8 to 11.
fn expected(world: &World) -> [u32; 4] {
    let coordinate = [0, 1].map(|channel| attribute(world, 0, channel).to_bits());
    let word = |register| world.at(&WordPath::user_data(register), 0);
    let texel = world.texel(word(0), Some(word(8)), &coordinate);
    [0, 1, 2, 3].map(|channel: u8| {
        let color = attribute(world, 1, channel);
        let product = texel[usize::from(channel)] * color;
        half_to_float(half_toward_zero(product.to_bits())).to_bits()
    })
}

#[test]
fn translated_effects_compute_what_their_gl_source_does() {
    let Some(folder) = title::folder() else {
        println!("skipped: set PSXRS_GFX10_TITLE to an extracted PS5 title");
        return;
    };
    let programs = title::programs(&folder);
    for effect in EFFECTS {
        let hash = fragment_stage(&folder.join("assets/shaders").join(effect));
        assert_eq!(
            hash, TEXEL_TIMES_COLOR,
            "{effect}: its GL source is not the one the formula was written from"
        );
        let name = format!("{effect}:pixel");
        let named = programs.iter().find(|named| named.name == name);
        let program = &named.expect("the effect's pixel program").program;
        let user_data = program.user_data_count().expect("a count");
        let mut binary = program.binary(vec![0; user_data]).expect("an entry state");
        binary.registers.assume_2d_images = true;
        let program = Program::new(binary);
        let mut different = 0;
        for seed in 0..WORLDS {
            let world = World::new(seed, user_data);
            let agreement = program.compare(&world).expect("the interpreter's result");
            let [(ExportTarget::RenderTarget(0), found)] = agreement.exports[..] else {
                panic!("{:?}", agreement.exports);
            };
            let wanted = expected(&world);
            let matches = |(found, wanted): (Option<u32>, u32)| {
                found.is_some_and(|found| same(found, wanted))
            };
            if !found.into_iter().zip(wanted).all(matches) {
                different += 1;
                println!("{effect}, seed {seed}: {found:08x?}, not {wanted:08x?}");
            }
        }
        println!("{effect}: {different} of {WORLDS} results differ from its GL source");
        assert_eq!(different, 0);
    }
}
