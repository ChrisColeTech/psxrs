//! WIP, not for merging: texture levels where a quad is partly covered, or partly off. The
//! coordinates are computed in whole-quad mode, and each level of the texture is one colour,
//! so a pixel shows its level. Through `gpu::Host`, on physical device 1. Not run yet.
//! Opt-in: `PSXRS_VULKAN=1`. `llvm-mc -mcpu=bonaire` assembled the words, but for the
//! multiplications' inline constants.
#![allow(clippy::expect_used)]

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use gpu::model::descriptors::Texture;
use scene::{Memory, SCREEN, SIZE, TEXTURES, VERTEX, draw_programs, screen, tile};

/// m0, then attr0.x and attr0.y to v2 and v3: 0 to 1 over the screen, from the top left.
const START: [u32; 5] = [
    0xbefc_030c,
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
];
/// image_sample v[4:7], v[8:9], s[0:7], s[8:11] dmask:0xf
const SAMPLE: [u32; 2] = [0xf080_0f00, 0x0040_0408];
/// exp mrt0 v4, v5, v6, v7 done vm; s_endpgm
const END: [u32; 3] = [0xf800_180f, 0x0706_0504, 0xbf81_0000];
/// How far the coordinates move a pixel, in texels: the inline constants 1.0, 2.0 and 4.0.
/// Levels 0, 1 and 2 by hand: log2 of the texels on the longer axis, which both are.
const SCALES: [u32; 3] = [0xf2, 0xf4, 0xf6];
const COLORS: [u16; 3] = [0xf800, 0x07e0, 0x001f];
const SHOWN: [[u8; 3]; 3] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];

/// v8 and v9 are the scaled coordinates, computed between `s_wqm_b64 exec, exec` and
/// `s_mov_b64 exec, s[save:save + 1]`, which the start saves EXEC in.
fn section(scale: u32, [save, wqm, restore]: [u32; 3]) -> [u32; 5] {
    [save, wqm, 0x1010_0400 | scale, 0x1012_0600 | scale, restore]
}

/// Draws one pixel program for each scale, and gives each frame to `check` with its level.
fn frames(vertex: &[u32], pixel: &dyn Fn(u32) -> Vec<u32>, check: &dyn Fn(usize, &[[u8; 3]])) {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    // BC1 in the 1D thin mode, with three levels: one texel a pixel at scale 1.
    let third = 0xfac | 2 << 16 | 13 << 20 | 1 << 25 | 9 << 28;
    let size = (SIZE - 1) | (SIZE - 1) << 14;
    let words = [
        (TEXTURES >> 8) as u32,
        35 << 20,
        size,
        third,
        (SIZE - 1) << 13,
        0,
        0,
        0,
    ];
    // Clamped, point filters, every level allowed.
    let sampler = [0x92, 0xfff << 12, 1 << 26, 0];
    let resources = [&words[..], &sampler].concat();
    for (level, scale) in SCALES.into_iter().enumerate() {
        let host = Host::create(gpu::HostOptions::default()).expect("host");
        println!("graphics: {}", host.describe().expect("describe"));
        let memory = Memory::new(0x40_0000);
        let surface = Texture::from_words(words).surface().expect("surface");
        tile(&memory, TEXTURES, &surface, &|level, _, _, _| {
            let color = COLORS[level].to_le_bytes();
            [color, color, [0; 2], [0; 2]].concat()
        });
        let code = pixel(scale);
        draw_programs(&host, &memory, SCREEN, (vertex, &[]), (&code, &resources));
        let found = screen(&host, &memory);
        assert_eq!(found.len(), (SIZE * SIZE) as usize, "a whole frame");
        check(level, &found);
    }
}

#[test]
fn a_partly_covered_quad_reads_the_whole_quads_level() {
    // Half the screen: its edge runs from the top right to the bottom left.
    let mut vertex = VERTEX;
    (vertex[4], vertex[5]) = (0x1002_02f2, 0x1004_04f2);
    let pixel = |scale| {
        // s_mov_b64 s[14:15], exec; s_wqm_b64 exec, exec; the two; s_mov_b64 exec, s[14:15]
        let section = section(scale, [0xbe8e_047e, 0xbefe_0a7e, 0xbefe_040e]);
        [&START[..], &section, &SAMPLE, &END].concat()
    };
    frames(&vertex, &pixel, &|level, found| {
        let (mut inside, mut single, mut wrong) = (0, 0, 0);
        for (index, shown) in (0..).zip(found) {
            let (x, y) = (index % SIZE, index / SIZE);
            // A centre on the edge itself (x + y = 1023) isn't checked.
            if x + y + 1 >= SIZE {
                continue;
            }
            inside += 1;
            // The only pixel of its quad that is surely covered.
            single += u32::from(x % 2 == 0 && y % 2 == 0 && x + y + 2 == SIZE);
            wrong += u32::from(*shown != SHOWN[level]);
        }
        println!("level {level}: {inside} pixels, {single} in edge quads, {wrong} wrong");
        assert_eq!((single, wrong), (SIZE / 2, 0), "level {level}");
    });
}

#[test]
fn lanes_turned_on_by_their_quad_give_the_others_their_level() {
    let pixel = |scale| {
        let before = [
            0x7e08_0280, // v_mov_b32 v4, 0, then v5 and v6, and 1.0 in v7
            0x7e0a_0280,
            0x7e0c_0280,
            0x7e0e_02f2,
            0x1014_04ff, // v_mul_f32 v10, 512.0, v2
            0x4400_0000,
            0x7e14_410a, // v_fract_f32 v10, v10
            0x7c08_14f0, // v_cmp_gt_f32 vcc, 0.5, v10: the even columns
            0xbe90_246a, // s_and_saveexec_b64 s[16:17], vcc
        ];
        // s_mov_b64 s[18:19], exec; s_wqm_b64 exec, exec; the two; s_mov_b64 exec, s[18:19]
        let section = section(scale, [0xbe92_047e, 0xbefe_0a7e, 0xbefe_0412]);
        // s_mov_b64 exec, s[16:17]
        let after = [0xbefe_0410];
        [&START[..], &before, &section, &SAMPLE, &after, &END].concat()
    };
    frames(&VERTEX, &pixel, &|level, found| {
        let wrong = (0..).zip(found).filter(|(index, shown)| {
            let on = (index % SIZE).is_multiple_of(2);
            **shown != if on { SHOWN[level] } else { [0; 3] }
        });
        let wrong = wrong.count();
        println!("level {level}: {} pixels, {wrong} wrong", found.len());
        assert_eq!(wrong, 0, "level {level}");
    });
}
