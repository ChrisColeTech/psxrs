//! The packets of one draw, and those that go between two.

use super::*;

/// `IT_WRITE_DATA`.
pub fn write(address: u64, words: &[u32]) -> Vec<u32> {
    operation(0x37, &[&[0x500, address as u32, 0], words].concat())
}

pub fn bind(base: u32, address: u64, user: &[u32]) -> Vec<u32> {
    let head = [(address >> 8) as u32, 0, 0, (user.len() as u32) << 1];
    set(base, &[&head, user].concat())
}

/// A linear T# of a square, then a clamped point sampler.
pub fn resources(address: u64, side: u32, pitch: u32, format: u32) -> [u32; 12] {
    let size = (side - 1) * 0x4001;
    let (kind, pitch) = (0xfac | 8 << 20 | 9 << 28, (pitch - 1) << 13);
    let (base, format) = ((address >> 8) as u32, format << 20);
    [base, format, size, kind, pitch, 0, 0, 0, 0x92, 0, 0, 0]
}

/// The registers that every draw needs, and all the state a draw may have changed.
pub fn state(target: u64) -> Vec<u32> {
    let half = (SIDE as f32 / 2.0).to_bits();
    let color = 10 << 2 | 1 << 11;
    let tiles = SIDE * SIDE / 64 - 1;
    let base = (target >> 8) as u32;
    [
        set(0xa318, &[base, SIDE / 8 - 1, tiles, 0, color, 10]),
        set(0xa08e, &[0xf]),
        set(0xa202, &[0xcc_0010]),
        set(0xa10f, &[half, half, half, half, 1f32.to_bits(), 0]),
        set(0xa206, &[0x3f]),
        set(0xa204, &[1 << 19]),
        set(0xa205, &[0]),
        set(0xa200, &[0]),
        set(0xa1e0, &[0]),
        set(0xa000, &[0]),
        set(0xa010, &[0, 0]),
        set(0xa081, &[1 << 31, SIDE << 16 | SIDE]),
        set(0xa191, &[0]),
        set(0xa1b3, &[2]),
        set(0xc242, &[4]),
    ]
    .concat()
}

/// The depth target, and the value that the draw clears it to first, if it does.
pub fn with_depth(index: u32, clear: Option<u32>) -> Vec<u32> {
    let mut words = [
        set(0xa010, &[3, 0]),
        set(0xa014, &[(depth(index) >> 8) as u32]),
        set(0xa016, &[(SIDE / 8 - 1) * 0x801]),
    ]
    .concat();
    if let Some(value) = clear {
        words.extend([set(0xa000, &[1]), set(0xa00b, &[value])].concat());
    }
    words
}

/// Three vertices over the whole target, counted by the draw itself or by an index buffer.
pub fn vertices(indexed: bool) -> Vec<u32> {
    match indexed {
        false => operation(0x2d, &[3, 2]),
        true => {
            let indices = operation(0x27, &[3, INDICES as u32, 0, 3, 0]);
            [operation(0x2a, &[0]), indices].concat()
        }
    }
}

fn variant(random: &mut Random, start: u64) -> u64 {
    start + u64::from(random.below(VARIANTS)) * 0x400
}

/// The address and data format of a target that this draw doesn't draw into.
fn other_target(random: &mut Random, into: u32, tested: Option<u32>) -> (u64, u32) {
    match (random.one_in(3), tested) {
        (true, Some(0)) => (depth(1), DEPTH_TEXELS),
        (true, _) => (depth(0), DEPTH_TEXELS),
        _ => (color((into + 1 + random.below(DRAWN - 1)) % DRAWN), 10),
    }
}

/// One draw, with what it needs, over colour target `into`.
pub fn draw(random: &mut Random, into: u32) -> Vec<u32> {
    let mut words = state(color(into));
    let [left, top, width, height] = [0; 4].map(|_: u32| random.below(SIDE / 2));
    let (right, bottom) = (left + width + 1, top + height + 1);
    let scissor = [1 << 31 | top << 16 | left, bottom << 16 | right];
    words.extend(set(0xa081, &scissor));
    let alpha = 1 << 30 | 4 | 5 << 8;
    let blends = [0, alpha, 1 << 30 | 1 | 1 << 8, 1 << 30 | 13 | 14 << 8];
    words.extend(set(0xa1e0, &[blends[random.below(4) as usize]]));
    words.extend(set(0xa105, &[0; 4].map(|_: u32| random.part())));
    let tested = random.one_in(3).then(|| random.below(DEPTHS));
    if let Some(index) = tested {
        let clear = random.one_in(4).then(|| random.part());
        words.extend(with_depth(index, clear));
        // Test and write, with any comparison.
        words.extend(set(0xa200, &[6 | random.below(8) << 4]));
    }
    let (vertex, z) = (variant(random, VERTICES), random.part());
    let (pixel, user) = match random.below(5) {
        0 | 1 => {
            let user = [0; 4].map(|_: u32| random.part());
            (variant(random, FLAT), user.to_vec())
        }
        2 => (COLORED, Vec::new()),
        3 => {
            let user = resources(picture(random.below(TEXTURES)), 8, 16, 10);
            (variant(random, SAMPLED), user.to_vec())
        }
        _ => {
            let (address, format) = other_target(random, into, tested);
            // Whole, or its top left.
            let side = [SIDE, SIDE - 28][random.below(2) as usize];
            let user = resources(address, side, SIDE, format);
            (variant(random, SAMPLED), user.to_vec())
        }
    };
    words.extend(match pixel {
        COLORED => bind(0x2c48, FETCHING, &[FETCH as u32, 0, TABLE as u32, 0]),
        _ => bind(0x2c48, vertex, &[z]),
    });
    words.extend(bind(0x2c08, pixel, &user));
    words.extend(vertices(random.one_in(2)));
    words
}

/// A packet that changes what later draws read, or that says the earlier ones are done.
pub fn between(random: &mut Random, label: u32) -> Vec<u32> {
    let address = LABEL as u32;
    match random.below(6) {
        0 => write(STREAM, &[random.below(1 << 24); 3]),
        1 => write(picture(random.below(TEXTURES)), &texels(random)),
        // The draw's third index: the second vertex again covers nothing.
        2 => write(INDICES + 4, &[1 + random.below(2)]),
        3 => operation(0x47, &[0x504, address, 1 << 29, label, 0]),
        4 => {
            let wait = operation(0x3c, &[0x13, address, 0, label, u32::MAX, 10]);
            [operation(0x48, &[0x2f, address, 2 << 29, label]), wait].concat()
        }
        // A DMA copy of one texture over another.
        _ => {
            let [from, to] = [0; 2].map(|_: u32| picture(random.below(TEXTURES)) as u32);
            operation(0x50, &[0, from, 0, to, 0, 512])
        }
    }
}
