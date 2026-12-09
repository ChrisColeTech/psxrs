//! What a program meets outside itself, made up from a seed. Memory, textures and attribute
//! planes are functions, so any address and any descriptor has a value. The interpreter and
//! the IR evaluator use the same world, and a texture read hashes its coordinates: a
//! difference in one bit of a coordinate changes every later result.

use std::collections::BTreeMap;

use shader::{FetchedBuffer, Input, WordPath};

pub struct World {
    pub seed: u64,
    pub user_data: Vec<u32>,
    /// The barycentric weights of this pixel.
    pub weights: [f32; 2],
    /// Window x, y, depth and w.
    pub position: [f32; 4],
    /// The layer of the target a pixel's primitive is drawn to.
    pub layer: u32,
    pub vertex: u32,
    pub instance: u32,
    /// A compute thread's number in its group, and the group's in the dispatch.
    pub thread: [u32; 3],
    pub group: [u32; 3],
    /// Dwords that are not made up, by address.
    pub set: BTreeMap<u64, u32>,
    /// The memory of each formatted load.
    pub fetched: Vec<Fetched>,
}

/// A formatted load's binding: what it is for, how many bytes before the buffer it starts,
/// and its length.
pub struct Fetched {
    pub buffer: FetchedBuffer,
    pub before: u32,
    pub bytes: u32,
}

/// From here on memory holds any bits, not only reasonable floats, in a world with formatted
/// loads. Other worlds' programs count loops with words from any address.
pub const ANY_BITS: u64 = 1 << 47;
const ADDRESS_MASK: u64 = 0xffff_ffff_fffc;

pub fn scramble(value: u64) -> u64 {
    let mut mixed = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ mixed >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ mixed >> 31
}

/// A float as it is hashed: one NaN, and one zero.
fn canonical(bits: u32) -> u32 {
    let value = f32::from_bits(bits);
    if value.is_nan() {
        f32::NAN.to_bits()
    } else if value == 0.0 {
        0
    } else {
        bits
    }
}

impl World {
    pub fn new(seed: u64, user_data: usize) -> Self {
        let mut world = Self {
            seed,
            user_data: Vec::new(),
            weights: [0.0; 2],
            position: [0.0; 4],
            layer: 0,
            vertex: 0,
            instance: 0,
            thread: [0; 3],
            group: [0; 3],
            set: BTreeMap::new(),
            fetched: Vec::new(),
        };
        let count = user_data as u64;
        world.user_data = (0..count)
            .map(|key| world.float(1, key).to_bits())
            .collect();
        world.weights = [0, 1].map(|key| world.unit(2, key) * 0.5);
        // Near the origin in half of the worlds, where the limits a program reads are.
        let range = if seed.is_multiple_of(2) { 64.0 } else { 4.0 };
        world.position = [0, 1, 2, 3].map(|key| (world.unit(3, key) * range).floor() + 0.5);
        world.layer = (world.hash(9, 0) % 8) as u32;
        world
    }

    fn hash(&self, domain: u64, key: u64) -> u64 {
        scramble(scramble(self.seed ^ domain << 56) ^ key)
    }

    /// From 0 up to 1.
    fn unit(&self, domain: u64, key: u64) -> f32 {
        (self.hash(domain, key) >> 40) as f32 / (1 << 24) as f32
    }

    /// A number a program may meet. Exact values are common, so that every compare and
    /// every side of a branch is taken in some world, and none is too large for a loop.
    fn float(&self, domain: u64, key: u64) -> f32 {
        let unit = self.unit(domain, key);
        match self.hash(domain, !key) % 8 {
            0 => 0.0,
            1 => 1.0,
            2 => -1.0,
            3 => unit * 40.0,
            4 => unit * -4.0,
            5 => unit * 2.0 - 1.0,
            _ => unit,
        }
    }

    pub fn memory(&self, address: u64) -> u32 {
        let address = address & ADDRESS_MASK;
        match self.set.get(&address) {
            Some(word) => *word,
            None if address >= ANY_BITS && !self.fetched.is_empty() => self.hash(8, address) as u32,
            None => self.float(4, address).to_bits(),
        }
    }

    /// What the hardware loads at entry.
    pub fn input(&self, input: Input) -> u32 {
        match input {
            Input::VertexId => self.vertex,
            Input::InstanceId => self.instance,
            // The leading face flag: the test interpreter's draws are front faces.
            Input::FrontFace => 1,
            Input::FragmentPosition(axis) => self.position[usize::from(axis)].to_bits(),
            Input::Barycentric { component, .. } => self.weights[usize::from(component)].to_bits(),
            Input::PrimitiveMask => 0,
            Input::ThreadId(axis) => self.thread[usize::from(axis)],
            Input::GroupId(axis) => self.group[usize::from(axis)],
            // A subgroup of 32, as the test device's: the thread's x modulo 32.
            Input::SubgroupLane => self.thread[0] % 32,
            // The wave's number in a group of two waves of 64 (`translate/mesh.rs`).
            Input::MeshWaveInfo => {
                let wave = self.thread[0] / 64;
                wave << 24 | 2 << 28 | if wave == 0 { 0x101 } else { 0 }
            }
            // The fragment's `Layer`, as the draw's vertex program exported it.
            Input::Ancillary { class } => self.layer << 16 | u32::from(class),
            Input::VertexWord {
                index,
                channel,
                vertex,
            } => self.vertex_word(index, channel, vertex),
        }
    }

    /// One dword of a formatted load's binding. Outside the binding is a fault here.
    pub fn bound(&self, load: u32, dword: u32) -> u32 {
        let fetched = &self.fetched[load as usize];
        let offset = u64::from(dword) * 4;
        assert!(
            offset + 4 <= u64::from(fetched.bytes),
            "load {load} reads dword {dword} of {} bytes",
            fetched.bytes
        );
        self.memory(fetched.buffer.address() - u64::from(fetched.before) + offset)
    }

    /// The draw word at a path, `skip` dwords on: a user word, or a word behind pointers.
    pub fn at(&self, path: &WordPath, skip: u32) -> u32 {
        let path = path.offset(skip).expect("a path");
        let user = |index: u8| self.user_data[usize::from(index)];
        let Some((last, pointers)) = path.hops.split_last() else {
            return user(path.register);
        };
        let wide = |low: u32, high: u32| u64::from(high) << 32 | u64::from(low);
        let mut base = wide(user(path.register), user(path.register + 1));
        for hop in pointers {
            let next = base.wrapping_add(4 * u64::from(*hop));
            base = wide(self.memory(next), self.memory(next.wrapping_add(4)));
        }
        self.memory(base.wrapping_add(4 * u64::from(*last)))
    }

    /// What a scalar load at a register's offset reads: each part drops its low two bits.
    pub fn behind(&self, pointer: &WordPath, bytes: u32, dword: u8) -> u32 {
        let (low, high) = (self.at(pointer, 0), self.at(pointer, 1));
        let base = (u64::from(high & 0xffff) << 32 | u64::from(low)) & !3;
        self.memory(base + u64::from(bytes & !3) + 4 * u64::from(dword))
    }

    /// An attribute channel's value at the first vertex, and its change along each weight.
    pub fn plane(&self, attribute: u8, channel: u8) -> [f32; 3] {
        let key = u64::from(attribute) << 8 | u64::from(channel) << 4;
        // Some channels are one exact value across the primitive, as a flag is.
        match self.hash(7, key) % 4 {
            0 => [1.0, 0.0, 0.0],
            1 => [0.0, 0.0, 0.0],
            _ => [0, 1, 2].map(|part| self.unit(5, key | part)),
        }
    }

    /// A channel's word as vertex `vertex` wrote it: two 16-bit floats, low half first.
    pub fn vertex_word(&self, attribute: u8, channel: u8, vertex: u8) -> u32 {
        let half = |high: u8| {
            let plane = self.plane(attribute, channel << 1 | high);
            super::interpreter::half_nearest(plane[usize::from(vertex)] * 3.0 - 1.0)
        };
        half(0) | half(1) << 16
    }

    /// What a texture gives. The descriptors are known by their first words.
    pub fn texel(&self, image: u32, sampler: Option<u32>, coordinates: &[u32]) -> [f32; 4] {
        let start = u64::from(image) << 32 | u64::from(sampler.unwrap_or(1));
        let key = coordinates.iter().fold(scramble(start), |key, bits| {
            scramble(key ^ u64::from(canonical(*bits)))
        });
        [0, 1, 2, 3].map(|channel| self.unit(6, key ^ channel))
    }
}

/// The same word, where any NaN is as good as another. Nothing else is let through.
pub fn same(left: u32, right: u32) -> bool {
    let nan = |bits| f32::from_bits(bits).is_nan();
    left == right || (nan(left) && nan(right)) || (left | right) << 1 == 0
}
