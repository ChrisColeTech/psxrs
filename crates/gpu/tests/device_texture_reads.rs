#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a texture compared as it is read ("(f)", docs/waves/READS.md),
//! through `gpu::Host` on physical device 1. One pixel program samples the same texture
//! through two descriptors, so one draw reads it twice; guest memory changes between the two
//! reads, counts the bytes read, or refuses one. Every pixel is checked.

#[path = "support/texture_scene.rs"]
mod scene;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use gpu::Host;
use os::{CommandBuffer, GraphicsHost, GuestAccess, RegistryError};
use scene::{BASE, Memory, SCREEN, SIZE, TEXTURES, VERTEX, operation, place, screen, state};

/// 1024 x 1024 RGBA, linear: 4 MB, 16 blocks.
const LENGTH: u64 = (SIZE * SIZE * 4) as u64;
const TABLE: u64 = BASE + 0x8000;
/// Where `changed` starts to differ from `original`: block 9.
const CHANGED_ROW: u32 = 600;

/// Loads two copies of one T# and a sampler from the table that s[0:1] points to, samples
/// both at the coordinates, and writes the first's red and blue and the second's green.
const PIXEL: [u32; 19] = [
    0xc0c2_0100, // s_load_dwordx8 s[4:11], s[0:1], 0
    0xc086_0108, // s_load_dwordx4 s[12:15], s[0:1], 8
    0xc0c8_010c, // s_load_dwordx8 s[16:23], s[0:1], 12
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xbefc_0302, // s_mov_b32 m0, s2
    0xc808_0000, // v_interp_p1_f32 v2, v0, attr0.x
    0xc809_0001, // v_interp_p2_f32 v2, v1, attr0.x
    0xc80c_0100, // v_interp_p1_f32 v3, v0, attr0.y
    0xc80d_0101, // v_interp_p2_f32 v3, v1, attr0.y
    0x7e08_0280, // v_mov_b32 v4, 0
    0x7e0a_0280, // v_mov_b32 v5, 0
    0xf090_0f00, // image_sample_l v[6:9], v[2:5], s[4:11], s[12:15] dmask:0xf
    0x0061_0602,
    0xf090_0f00, // image_sample_l v[10:13], v[2:5], s[16:23], s[12:15] dmask:0xf
    0x0064_0a02,
    0xbf8c_0f70, // s_waitcnt vmcnt(0)
    0xf800_180f, // exp mrt0 v6, v11, v8, v9 done vm
    0x0908_0b06,
    0xbf81_0000, // s_endpgm
];

fn original(x: u32, y: u32) -> [u8; 4] {
    [x as u8, y as u8, (x * 3 + y * 5) as u8, 255]
}

fn changed(x: u32, y: u32) -> [u8; 4] {
    let [r, g, b, a] = original(x, y);
    match y < CHANGED_ROW {
        true => [r, g, b, a],
        false => [!r, g ^ 0x5a, !b, a],
    }
}

fn texels(texel: fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    (0..SIZE * SIZE)
        .flat_map(|index| texel(index % SIZE, index / SIZE))
        .collect()
}

/// The memory, watched: the bytes read in the texture, how many reads ended at its end (one
/// for each use), new bytes for the texture after a given use, and an address it refuses.
struct Watched {
    memory: Memory,
    read: AtomicU64,
    uses: AtomicU64,
    next: Mutex<Option<(u64, Vec<u8>)>>,
    refused: Mutex<Option<u64>>,
}

impl GuestAccess for Watched {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let end = address + bytes.len() as u64;
        let refused = *self.refused.lock().expect("refused");
        if refused.is_some_and(|at| (address..end).contains(&at)) {
            let what = format!("{address:#x}+{:#x}", bytes.len());
            return Err(RegistryError::new("watched memory", "read", what));
        }
        self.memory.read(address, bytes)?;
        if address >= TEXTURES && end <= TEXTURES + LENGTH {
            self.read.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        }
        if address >= TEXTURES && end == TEXTURES + LENGTH {
            let uses = self.uses.fetch_add(1, Ordering::Relaxed) + 1;
            let mut next = self.next.lock().expect("next");
            if next.as_ref().is_some_and(|(after, _)| *after == uses) {
                let (_, texture) = next.take().expect("bytes");
                self.memory.put(TEXTURES, &texture);
            }
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }
}

fn host() -> Option<Host> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(gpu::HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    Some(host)
}

fn guest() -> Watched {
    let memory = Memory::new((TEXTURES - BASE + LENGTH) as usize);
    let third = 0xfac | 8 << 20 | 9 << 28;
    let size = (SIZE - 1) | (SIZE - 1) << 14;
    let texture = [
        (TEXTURES >> 8) as u32,
        10 << 20,
        size,
        third,
        (SIZE - 1) << 13,
        0,
        0,
        0,
    ];
    let sampler = [0x92, 0xfff << 12, 1 << 26, 0];
    memory.words(TABLE, &[&texture[..], &sampler, &texture].concat());
    Watched {
        memory,
        read: AtomicU64::new(0),
        uses: AtomicU64::new(0),
        next: Mutex::new(None),
        refused: Mutex::new(None),
    }
}

/// One draw over the screen; answers the bytes it read in the texture.
fn draw(host: &Host, guest: &Watched) -> Result<u64, RegistryError> {
    let user = [TABLE as u32, (TABLE >> 32) as u32];
    let mut words = state(&guest.memory, SCREEN, (&VERTEX, &[]), (&PIXEL, &user));
    words.extend(operation(0x2d, &[3, 2]));
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let commands = place(&guest.memory, BASE + 0x2000, &words);
    let before = guest.read.load(Ordering::Relaxed);
    host.submit(&[(commands, none)], guest)?;
    Ok(guest.read.load(Ordering::Relaxed) - before)
}

/// Every pixel: red and blue from `first`, green from `second`.
fn shows(
    host: &Host,
    guest: &Watched,
    first: fn(u32, u32) -> [u8; 4],
    second: fn(u32, u32) -> [u8; 4],
    what: &str,
) {
    let found = screen(host, &guest.memory);
    assert_eq!(found.len(), (SIZE * SIZE) as usize, "{what}: a whole frame");
    for (index, pixel) in (0..).zip(found) {
        let (x, y) = (index % SIZE, index / SIZE);
        let wanted = [first(x, y)[0], second(x, y)[1], first(x, y)[2]];
        assert_eq!(pixel, wanted, "{what}: ({x}, {y})");
    }
}

/// Each use reads every byte, also when its kept image matches; memory that changes between
/// a draw's two reads shows in the second binding only, in either order.
#[test]
fn one_draw_reads_a_texture_twice_while_memory_changes() {
    let Some(host) = host() else { return };
    let guest = guest();
    let read = |host: &Host| draw(host, &guest).expect("drawn");
    guest.memory.put(TEXTURES, &texels(original));
    assert_eq!(read(&host), 2 * LENGTH, "new");
    shows(&host, &guest, original, original, "new");
    assert_eq!(read(&host), 2 * LENGTH, "kept");
    shows(&host, &guest, original, original, "kept");

    // The first read matches the kept image; the second finds the change.
    let uses = guest.uses.load(Ordering::Relaxed);
    *guest.next.lock().expect("next") = Some((uses + 1, texels(changed)));
    assert_eq!(read(&host), 2 * LENGTH, "kept, then changed");
    shows(&host, &guest, original, changed, "kept, then changed");

    // The first read differs from the kept image; the second matches it.
    guest.memory.put(TEXTURES, &texels(original));
    let uses = guest.uses.load(Ordering::Relaxed);
    *guest.next.lock().expect("next") = Some((uses + 1, texels(changed)));
    assert_eq!(read(&host), 2 * LENGTH, "changed, then kept");
    shows(&host, &guest, original, changed, "changed, then kept");

    for what in ["changed again", "kept again"] {
        assert_eq!(read(&host), 2 * LENGTH, "{what}");
        shows(&host, &guest, changed, changed, what);
    }
}

/// A read refused partway, while the kept image matches and after it differed: the error of
/// the whole range's read, and nothing drawn. Then the next draw shows memory.
#[test]
fn a_refused_texture_read_draws_nothing() {
    let Some(host) = host() else { return };
    let guest = guest();
    guest.memory.put(TEXTURES, &texels(original));
    draw(&host, &guest).expect("drawn");
    for texture in [original, changed] {
        guest.memory.put(TEXTURES, &texels(texture));
        *guest.refused.lock().expect("refused") = Some(TEXTURES + LENGTH - 1);
        let error = draw(&host, &guest).expect_err("refused").to_string();
        let whole = format!("{TEXTURES:#x}+{LENGTH:#x}");
        assert!(error.contains(&whole), "{error}");
        shows(&host, &guest, original, original, "nothing drawn");
        *guest.refused.lock().expect("refused") = None;
    }
    draw(&host, &guest).expect("drawn");
    shows(&host, &guest, changed, changed, "drawn");
}
