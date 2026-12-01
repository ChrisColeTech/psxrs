#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): integer vertex attributes on physical device 1, through
//! `gpu::Host`. A fetch shader loads them, the vertex program turns them into floats, and the
//! whole frame is the colour they give. Small integers are denormal as floats: they must
//! arrive unchanged.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use scene::{BASE, Memory, SCREEN, SIZE, VERTEX, draw_programs, screen};

/// Loads the first V# behind s[2:3] and its attribute into v[8:11], and returns to s[0:1].
const FETCH: [u32; 4] = [0xc082_0300, 0xe00c_2000, 0x8001_0800, 0xbe80_2000];

/// The scene's vertex program after `s_swappc_b64 s[0:1], s[0:1]`, whose parameter 0 is the
/// attribute's first three integers over 255.
fn vertex() -> Vec<u32> {
    let mut code = vec![0xbe80_2100];
    code.extend(&VERTEX[..14]);
    let scale = (1.0f32 / 255.0).to_bits();
    for register in 8..11u32 {
        // v_cvt_f32_u32 vN, vN, then v_mul_f32 vN, literal, vN
        code.push(0x7e00_0d00 | register << 17 | register);
        code.extend([0x1000_00ff | register << 17 | register << 9, scale]);
    }
    // exp param0 v8, v9, v10, v6, then s_endpgm
    code.extend([0xf800_020f, 0x060a_0908, 0xbf81_0000]);
    code
}

/// Interpolates parameter 0 and exports it as the colour.
const PIXEL: [u32; 11] = [
    0xbefc_0300, // s_mov_b32 m0, s0
    0xc808_0000, // v_interp_p1_f32 v2, v0, attr0.x
    0xc809_0001, // v_interp_p2_f32 v2, v1, attr0.x
    0xc80c_0100, // v_interp_p1_f32 v3, v0, attr0.y
    0xc80d_0101, // v_interp_p2_f32 v3, v1, attr0.y
    0xc810_0200, // v_interp_p1_f32 v4, v0, attr0.z
    0xc811_0201, // v_interp_p2_f32 v4, v1, attr0.z
    0x7e0a_02f2, // v_mov_b32 v5, 1.0
    0xf800_180f, // exp mrt0 v2, v3, v4, v5 done vm
    0x0504_0302,
    0xbf81_0000, // s_endpgm
];

#[test]
fn integer_attributes_reach_the_vertex_program_unchanged() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory::new(0x1_0000);
    let (fetch, table, data) = (BASE + 0x4000, BASE + 0x5000, BASE + 0x6000);
    memory.words(fetch, &FETCH);
    let bytes: Vec<u8> = [[1, 37, 255, 0]; 3].concat();
    let halves: Vec<u8> = bytes.iter().flat_map(|value| [*value, 0]).collect();
    // (data format, number format, stride, the vertices)
    let cases = [(10, 4, 4, &bytes), (12, 5, 8, &halves), (12, 4, 8, &halves)];
    for (format, number, stride, vertices) in cases {
        memory.put(data, vertices);
        let word = 0xfac | number << 12 | format << 15;
        memory.words(table, &[data as u32, stride << 16, 3, word]);
        let user = [fetch as u32, 0, table as u32, 0];
        draw_programs(&host, &memory, SCREEN, (&vertex(), &user), (&PIXEL, &[]));
        let found = screen(&host, &memory);
        assert_eq!(found.len(), (SIZE * SIZE) as usize, "a whole frame");
        let wrong = found.iter().find(|pixel| **pixel != [1, 37, 255]);
        assert_eq!(wrong, None, "data format {format}, number format {number}");
    }
}
