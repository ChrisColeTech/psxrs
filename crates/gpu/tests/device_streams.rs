#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a vertex fetch past its V#'s records reads 0, as on the console
//! (docs/waves/READS.md, W-STREAMS), on physical device 1 through `gpu::Host`. A second stream
//! with non-zero bytes is placed right after the first one in the draw's memory, so a binding
//! that runs to the end of that memory, or a device that doesn't check, reads those bytes.
//! The frame is the first attribute's x, y and w.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::Host;
use os::{CommandBuffer, GraphicsHost};
use scene::{BASE, Memory, SCREEN, SIZE, VERTEX, operation, place, screen, state};

/// Loads the V#s at dwords 0 and 4 behind s[2:3], then the first one's attribute into v[8:11]
/// and the second one's into v[12:15], and returns to s[0:1].
const FETCH: [u32; 7] = [
    0xc082_0300, // s_load_dwordx4 s[4:7], s[2:3], 0
    0xc084_0304, // s_load_dwordx4 s[8:11], s[2:3], 4
    0xe00c_2000, // buffer_load_format_xyzw v[8:11], v0, s[4:7], 0 idxen
    0x8001_0800,
    0xe00c_2000, // buffer_load_format_xyzw v[12:15], v0, s[8:11], 0 idxen
    0x8002_0c00,
    0xbe80_2000, // s_setpc_b64 s[0:1]
];

/// The scene's vertex program after the fetch: parameter 0 is the first attribute's x, y and
/// w, and parameter 1 the whole second one (so that its stream is declared).
fn vertex() -> Vec<u32> {
    let mut code = vec![0xbe80_2100];
    code.extend(&VERTEX[..14]);
    // exp param0 v8, v9, v11, v6; exp param1 v12, v13, v14, v15; s_endpgm
    let exports = [0xf800_020f, 0x060b_0908, 0xf800_021f, 0x0f0e_0d0c];
    code.extend(exports.into_iter().chain([0xbf81_0000]));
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

/// A float V# word 3: channels x, y, z, w and number format 7, with `format`.
fn word3(format: u32) -> u32 {
    0xfac | 7 << 12 | format << 15
}

/// Draws three vertices with the first stream's `records` and data `format`, and answers
/// every distinct colour of the frame, or the submit's error.
fn frame(host: &Host, memory: &Memory, records: u32, format: u32) -> Result<Vec<[u8; 3]>, String> {
    let (fetch, table, first, second) =
        (BASE + 0x4000, BASE + 0x5000, BASE + 0x6000, BASE + 0x8000);
    memory.words(fetch, &FETCH);
    // The first stream: 512-byte records of 0.2, 0.4, 0.6, 0.8.
    for record in 0..3 {
        memory.floats(first + record * 512, &[0.2, 0.4, 0.6, 0.8]);
    }
    // The second: 16 KB of 0.5 with stride 0, so it is copied whole, right after the first
    // one's place in the draw's memory.
    memory.floats(second, &[0.5; 4 * 1024]);
    let mut words = vec![first as u32, 512 << 16, records, word3(format)];
    words.extend([second as u32, 0, 16 * 1024, word3(14)]);
    memory.words(table, &words);
    let user = [fetch as u32, 0, table as u32, 0];
    let mut words = state(memory, SCREEN, (&vertex(), &user), (&PIXEL, &[]));
    words.extend(operation(0x2d, &[3, 2]));
    let commands = place(memory, BASE + 0x2000, &words);
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let submitted = host.submit(&[(commands, none)], memory);
    submitted.map_err(|error| error.to_string())?;
    let mut colours = screen(host, memory);
    assert_eq!(colours.len(), (SIZE * SIZE) as usize, "a whole frame");
    colours.sort_unstable();
    colours.dedup();
    Ok(colours)
}

#[test]
fn a_fetch_past_the_records_reads_zero() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    let memory = Memory::new(0x2_0000);
    let frame = |records, format| frame(&host, &memory, records, format);
    // Inside the records: every vertex reads its attribute, the same in each record.
    assert_eq!(frame(3, 14), Ok(vec![[51, 102, 204]]), "32_32_32_32 inside");
    // Past them: the console reads 0 in every channel, w included.
    assert_eq!(frame(0, 14), Ok(vec![[0, 0, 0]]), "32_32_32_32 past");
    // Three channels: Vulkan fills w with 1 inside the records, as before.
    assert_eq!(frame(3, 13), Ok(vec![[51, 102, 255]]), "32_32_32 inside");
    // Past them the device would read w as 1 (measured on this wave's first commit, where it
    // drew [0, 0, 255]), and the console reads 0: refused by name.
    let past = frame(0, 13);
    let error = past.err().unwrap_or_default();
    assert!(error.contains("of 3 channels"), "{error}");
}
