//! A synthetic guest for a first draw: memory holding one PM4 command buffer that draws
//! three quads into a 320 x 184 BGRA target, with real GCN programs read from a title's file
//! at run time (`PSXRS_DRAW_PROGRAMS`, the Burst Re:Newal `eboot.bin`; never copied into the
//! repository). Left: one colour per corner (vertex `9696d94a`, pixel `0f1bbe8c`). Middle: one
//! colour from a constant buffer (vertex `74ba64f1`, the same pixel program). Right: an 8 x 8
//! linear texture of four quadrants (vertex `3154b35b`, pixel `618ad0d0`, whose input 0 is
//! routed to the vertex program's second parameter). The fetch shaders, vertex buffers,
//! descriptors and packets are built here, as a title builds them.

#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "scene/memory.rs"]
mod memory;

use os::{CommandBuffer, Surface};

pub use memory::{BASE, Memory};

pub const TARGET: u64 = 0x80_0000;
pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 180;
const TARGET_HEIGHT: u32 = 184;
const COLORED: (u64, u64) = (0x9696_d94a, 0x0f1b_be8c);
const CONSTANT: (u64, u64) = (0x74ba_64f1, 0x0f1b_be8c);
const TEXTURED: (u64, u64) = (0x3154_b35b, 0x618a_d0d0);
/// The middle quad's colour, in its constant buffer.
pub const ORANGE: [f32; 4] = [1.0, 0.5, 0.0, 1.0];

fn operation(opcode: u8, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | u32::from(opcode) << 8;
    [&[header], body].concat()
}

/// A register-set packet: 0x69 context (from 0xa000), 0x76 shader (0x2c00), 0x79 user
/// configuration (0xc000).
fn set(register: u32, values: &[u32]) -> Vec<u32> {
    let (opcode, base) = match register {
        0xa000..0xc000 => (0x69, 0xa000),
        0xc000.. => (0x79, 0xc000),
        _ => (0x76, 0x2c00),
    };
    operation(opcode, &[&[register - base], values].concat())
}

/// Copies the program with this hash, code and binary-info record, to `address`.
fn program(memory: &Memory, file: &[u8], hash: u64, address: u64) {
    let found = shader::find_programs(file)
        .into_iter()
        .find(|program| program.hash == hash && program.code_offset.is_some())
        .unwrap_or_else(|| panic!("PSXRS_DRAW_PROGRAMS has no program {hash:08x}"));
    let start = found.code_offset.expect("code");
    memory.put(address, &file[start..found.info_offset + 28]);
}

/// A fetch shader for `count` attributes: each loads its V# from the table behind s[2:3]
/// (`s_load_dwordx4 s[4:7], s[2:3], 4k`) and reads four channels indexed by the vertex
/// (`buffer_load_format_xyzw v[4+4k:7+4k], v0, s[4:7] idxen`); then `s_setpc_b64 s[0:1]`.
fn fetch_shader(count: u32) -> Vec<u32> {
    let mut code = Vec::new();
    for index in 0..count {
        let register = 4 + index * 4;
        code.push(0xc082_0300 | (index * 4));
        code.extend([0xe00c_2000, 0x8001_0000 | (register << 8)]);
    }
    code.push(0xbe80_2000);
    code
}

/// A V#: `count` records of `stride` bytes at `address`, floats (`data` 13 is three of them,
/// 14 four, 11 two), channels x, y, z, w.
fn vertex_buffer(address: u64, stride: u32, count: u32, data: u32) -> [u32; 4] {
    let format = 0xfac | 7 << 12 | data << 15;
    [address as u32, stride << 16, count, format]
}

/// The packets that bind a stage's program at `base` with its user data.
fn bind(base: u32, address: u64, user_data: &[u32]) -> Vec<u32> {
    let head = [(address >> 8) as u32, 0, 0, (user_data.len() as u32) << 1];
    set(base, &[&head, user_data].concat())
}

struct Quad {
    programs: (u64, u64),
    /// Left and right edge in clip space; the quad spans y from -0.8 to 0.8.
    edges: (f32, f32),
    /// Where the vertex program's parameter for pixel input 0 is.
    route: u32,
    pixel_user_data: Vec<u32>,
    attributes: u32,
    /// Whether vertex user data 4-7 holds the V# of a constant buffer with `ORANGE` in it.
    constants: bool,
}

/// Writes one quad's programs, buffers and tables at `at` and returns its packets.
fn quad(memory: &Memory, file: &[u8], at: u64, quad: &Quad) -> Vec<u32> {
    let (vertex, pixel, fetch, table) = (at, at + 0x1000, at + 0x2000, at + 0x2800);
    let (positions, colors, coordinates, indices) =
        (at + 0x3000, at + 0x3100, at + 0x3200, at + 0x3300);
    program(memory, file, quad.programs.0, vertex);
    program(memory, file, quad.programs.1, pixel);
    memory.words(fetch, &fetch_shader(quad.attributes));
    let (left, right) = quad.edges;
    // Top left, top right, bottom left, bottom right; y points up in clip space here.
    let corners = [(left, 0.8), (right, 0.8), (left, -0.8), (right, -0.8)];
    let flat: Vec<f32> = corners.iter().flat_map(|(x, y)| [*x, *y, 0.5]).collect();
    memory.floats(positions, &flat);
    let red_green_blue_white = [
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 1.0, 1.0, 1.0],
    ];
    memory.floats(colors, red_green_blue_white.as_flattened());
    memory.floats(coordinates, &[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    let buffers = [
        vertex_buffer(positions, 12, 4, 13),
        vertex_buffer(colors, 16, 4, 14),
        vertex_buffer(coordinates, 8, 4, 11),
    ];
    memory.words(table, buffers.as_flattened());
    let triangles: [u16; 6] = [0, 1, 2, 2, 1, 3];
    let index_bytes: Vec<u8> = triangles
        .iter()
        .flat_map(|index| index.to_le_bytes())
        .collect();
    memory.put(indices, &index_bytes);
    let mut vertex_user_data = vec![fetch as u32, 0, table as u32, 0];
    if quad.constants {
        memory.floats(at + 0x3400, &ORANGE);
        vertex_user_data.extend(vertex_buffer(at + 0x3400, 16, 1, 14));
    }
    [
        bind(0x2c48, vertex, &vertex_user_data),
        bind(0x2c08, pixel, &quad.pixel_user_data),
        set(0xa191, &[quad.route]),
        // 16-bit indices, then the indexed draw: size, address, count, initiator.
        operation(0x2a, &[0]),
        operation(0x27, &[6, indices as u32, 0, 6, 0]),
    ]
    .concat()
}

/// An 8 x 8 RGBA texture in a 16-texel pitch: quadrants red, green, blue, yellow; the padding
/// texels are magenta. Returns its T# (linear, type 2D) and a nearest, clamped S#.
fn texture(memory: &Memory, address: u64) -> Vec<u32> {
    let mut texels = Vec::new();
    for y in 0..8 {
        for x in 0..16 {
            texels.extend(match (x >= 8, x < 4, y < 4) {
                (true, _, _) => [255, 0, 255, 255],
                (_, true, true) => [255, 0, 0, 255],
                (_, false, true) => [0, 255, 0, 255],
                (_, true, false) => [0, 0, 255, 255],
                (_, false, false) => [255, 255, 0, 255],
            });
        }
    }
    memory.put(address, &texels);
    let image = [
        (address >> 8) as u32,
        10 << 20,
        7 | 7 << 14,
        0xfac | 8 << 20 | 9 << 28,
        15 << 13,
        0,
        0,
        0,
    ];
    [&image[..], &[0x92, 0, 0, 0]].concat()
}

/// The guest memory, the command buffer to submit and the display buffer it draws into.
pub fn build(file: &[u8]) -> (Memory, CommandBuffer, Surface) {
    let memory = Memory::new(0x2_0000);
    let (w, h) = (WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let viewport = [w, w, -h, h, 1.0, 0.0].map(f32::to_bits);
    let pitch_tiles = WIDTH / 8 - 1;
    let slice_tiles = WIDTH * TARGET_HEIGHT / 64 - 1;
    // 8-bit BGRA unorm (format 10, component swap 1), display tile mode.
    let target = [
        (TARGET >> 8) as u32,
        pitch_tiles,
        slice_tiles,
        0,
        10 << 2 | 1 << 11,
        10,
    ];
    let sampled = texture(&memory, BASE + 0xd000);
    let colored = Quad {
        programs: COLORED,
        edges: (-0.95, -0.4),
        route: 0,
        pixel_user_data: Vec::new(),
        attributes: 2,
        constants: false,
    };
    let constant = Quad {
        programs: CONSTANT,
        edges: (-0.3, 0.3),
        route: 0,
        pixel_user_data: Vec::new(),
        attributes: 1,
        constants: true,
    };
    let textured = Quad {
        programs: TEXTURED,
        edges: (0.4, 0.95),
        route: 1,
        pixel_user_data: sampled,
        attributes: 3,
        constants: false,
    };
    let packets = [
        set(0xa318, &target),
        set(0xa08e, &[0xf]),
        set(0xa202, &[0xcc_0010]),
        set(0xa10f, &viewport),
        set(0xa206, &[0x3f]),
        // Clip-space depth from 0 to w; no culling; no depth test; no blending.
        set(0xa204, &[1 << 19]),
        set(0xa205, &[0]),
        set(0xa200, &[0]),
        set(0xa1e0, &[0]),
        set(0xa1b3, &[2]),
        set(0xc242, &[4]),
        quad(&memory, file, BASE + 0x1000, &colored),
        quad(&memory, file, BASE + 0x5000, &constant),
        quad(&memory, file, BASE + 0x9000, &textured),
    ]
    .concat();
    memory.words(BASE, &packets);
    let commands = CommandBuffer {
        address: BASE,
        bytes: packets.len() as u32 * 4,
    };
    let surface = Surface {
        address: TARGET,
        width: WIDTH,
        height: HEIGHT,
        pitch: WIDTH,
        pixel_format: 0x8000_0000,
        tiled: true,
    };
    (memory, commands, surface)
}
