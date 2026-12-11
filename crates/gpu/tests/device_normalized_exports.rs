#![allow(dead_code, clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a gfx7 draw whose `SPI_SHADER_COL_FORMAT` says normalized
//! 16-bit integers (5 `UNORM16_ABGR`, 6 `SNORM16_ABGR`) hands its target the integers its
//! compressed export packed (`v_cvt_pknorm_*`), not 16-bit floats. First Light's G-buffer
//! normals are written this way: read as halves, a word of 0x3c00 or more was 1.0 or more
//! and one of 0x8000 or more negative, and the lighting had no normals. The target is read
//! back by sampling it over the 8-bit screen.

#[path = "support/texture_scene.rs"]
mod scene;

use gpu::{Host, HostOptions};
use os::{CommandBuffer, GraphicsHost};
use scene::{
    BASE, Memory, SCREEN, SIZE, VERTEX, draw_with, operation, own_level, place, screen, set, state,
};

const TARGET: u64 = 0x400_0000;
const SIGNED: u64 = 0x500_0000;
/// `16_16_16_16`: the data format of the target and of its T#.
const FORMAT: u32 = 12;
const UNORM: u32 = 0;
const SNORM: u32 = 1;
/// Clamped, point filters, the first level only.
const POINT: [u32; 4] = [0x92, 0, 0, 0];
/// v_mov_b32 v0, s0; v_mov_b32 v1, s1; exp mrt0 v0, v0, v1, v1 done compr vm; s_endpgm
const PACKED: [u32; 5] = [
    0x7e00_0200,
    0x7e02_0201,
    0xf800_1c0f,
    0x0000_0100,
    0xbf81_0000,
];

/// Draws the four 16-bit words over the target at `target`, of number type `number`,
/// exported as `SPI_SHADER_COL_FORMAT` value `export`.
fn draw(
    (host, memory): (&Host, &Memory),
    words: [u16; 4],
    (target, number, export): (u64, u32, u32),
) {
    let [red, green, blue, alpha] = words.map(u32::from);
    let user = [red | green << 16, blue | alpha << 16];
    let mut packets = state(memory, target, (&VERTEX, &[]), (&PACKED, &user));
    packets.extend(set(0xa31c, &[FORMAT << 2 | number << 8, 14]));
    packets.extend(set(0xa08e, &[0xf, 0xf]));
    packets.extend(set(0xa1c5, &[export]));
    packets.extend(operation(0x2d, &[3, 2]));
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let commands = place(memory, BASE + 0x2000, &packets);
    host.submit(&[(commands, none)], memory).expect("submit");
}

/// The target's red, green and blue as the 8-bit screen shows them, at its middle.
fn shown((host, memory): (&Host, &Memory), (target, number): (u64, u32)) -> [u8; 3] {
    let texture = [
        (target >> 8) as u32,
        FORMAT << 20 | number << 26,
        (SIZE - 1) | (SIZE - 1) << 14,
        0xfac | 14 << 20 | 9 << 28,
        (SIZE - 1) << 13,
        0,
        0,
        0,
    ];
    draw_with(host, memory, SCREEN, (texture, POINT), &own_level());
    let frame = screen(host, memory);
    assert_eq!(frame.len(), (SIZE * SIZE) as usize, "a whole frame");
    let middle = frame[(SIZE * SIZE / 2 + SIZE / 2) as usize];
    assert!(frame.iter().all(|pixel| *pixel == middle), "one colour");
    middle
}

fn close(found: [u8; 3], wanted: [u8; 3], what: &str) {
    let near = found.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(near, "{what}: {found:?}, not {wanted:?}");
}

#[test]
fn a_normalized_export_writes_integers_not_halves() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let host = Host::create(HostOptions::default()).expect("host");
    let memory = Memory::new(0x40_0000);
    // 0x1010 / 65535 is 16 / 255, 0x8080 128 / 255, 0xc0c0 192 / 255. As halves they are
    // 0.0005, a negative and a negative: 0, 0, 0.
    let on = (&host, &memory);
    draw(on, [0x1010, 0x8080, 0xc0c0, 0xffff], (TARGET, UNORM, 5));
    close(shown(on, (TARGET, UNORM)), [16, 128, 192], "unsigned");
    // 0x4040 / 32767 is 128 / 255, 0x7fff is 1, 0x8000 is -1 (the screen's 0). As halves
    // they are 2.0, a NaN and -0.0.
    draw(on, [0x4040, 0x7fff, 0x8000, 0x7fff], (SIGNED, SNORM, 6));
    close(shown(on, (SIGNED, SNORM)), [128, 255, 0], "signed");
}
