//! What the guest's memory holds before a scene's draws.

use super::*;

/// Interpolates parameter 0 and exports it as the colour (`device_attributes`).
const INTERPOLATE: &[u32] = &[
    0xbefc_0300,
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
    0xc810_0200,
    0xc811_0201,
    0x7e0a_02f2,
    0xf800_180f,
    0x0504_0302,
    0xbf81_0000,
];

/// The vertex program, whose parameter is the first attribute's integers over 255
/// (`device_attributes`).
fn fetching() -> Vec<u32> {
    let mut code = vec![0xbe80_2100]; // s_swappc_b64 s[0:1], s[0:1]
    code.extend(&VERTEX[..14]);
    let scale = (1.0f32 / 255.0).to_bits();
    for register in 8..11u32 {
        code.push(0x7e00_0d00 | register << 17 | register);
        code.extend([0x1000_00ff | register << 17 | register << 9, scale]);
    }
    code.extend([0xf800_020f, 0x060a_0908, 0xbf81_0000]);
    code
}

/// Every program, texture, stream and index.
pub fn memory(random: &mut Random) -> Memory {
    let memory = Memory::new(0x20_0000);
    // v_mov_b32 v0 to v3, s0 to s3, then exp mrt0 v0, v1, v2, v3 done vm
    let mut flat: Vec<u32> = (0..4).map(|at| 0x7e00_0200 | at << 17 | at).collect();
    flat.extend([0xf800_180f, 0x0302_0100, 0xbf81_0000]);
    let mut vertex = VERTEX.to_vec();
    vertex[10] = 0x7e0a_0200; // v_mov_b32 v5, s0, which is z
    for variant in 0..VARIANTS {
        // v_mov_b32 v20, the variant
        let unused = [0x7e28_02ff, variant + 100];
        let at = u64::from(variant) * 0x400;
        let kinds = [
            (FLAT, flat.clone()),
            (SAMPLED, own_level()),
            (VERTICES, vertex.clone()),
        ];
        for (start, code) in kinds {
            memory.words(start + at, &program(&[&unused[..], &code].concat()));
        }
    }
    memory.words(COLORED, &program(INTERPOLATE));
    memory.words(FETCHING, &program(&fetching()));
    let fetch = [0xc082_0300, 0xe00c_2000, 0x8001_0800, 0xbe80_2000];
    memory.words(FETCH, &fetch);
    let format = 0xfac | 4 << 12 | 10 << 15;
    memory.words(TABLE, &[STREAM as u32, 4 << 16, 3, format]);
    memory.words(STREAM, &[random.below(1 << 24); 3]);
    memory.words(INDICES, &[0x0001_0000, 2]);
    for index in 0..TEXTURES {
        memory.words(picture(index), &texels(random));
    }
    memory
}

/// An 8 x 8 texture in a 16-texel pitch, of two colours.
pub fn texels(random: &mut Random) -> Vec<u32> {
    let colors = [0; 2].map(|_: u32| random.below(1 << 24) | 0xff00_0000);
    (0..16 * 8).map(|at| colors[at / 4 % 2]).collect()
}
