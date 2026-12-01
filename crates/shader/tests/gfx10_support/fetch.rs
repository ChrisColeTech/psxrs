//! Made-up attribute words, V#s and index bases for the game vertex programs' fetch, and the
//! draw's side of it: what `FetchPlan` gives, and the bindings that follow from it.

use std::collections::BTreeMap;

use shader::{FetchPlan, FetchedBuffer, ShaderBinary, fetch_plan};

use super::compare::Program;
use super::interpreter::layout;
use super::world::{ANY_BITS, Fetched, World, scramble};

/// Where the user data's two tables are. Their low bits are ignored.
const BUFFERS: u64 = 0x10_0000_0000;
const ATTRIBUTES: u64 = 0x20_0000_0000;
/// The fields of an attribute word.
pub const FORMAT_SHIFT: u32 = 7;
pub const OFFSET_SHIFT: u32 = 14;
pub const INSTANCE: u32 = 1 << 26;

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: u32) -> u32 {
        self.0 = scramble(self.0);
        (self.0 >> 16) as u32 % limit
    }

    pub fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u32) as usize]
    }
}

/// One draw's tables and user data.
pub struct Tables {
    pub user_data: Vec<u32>,
    pub memory: BTreeMap<u64, u32>,
}

fn format(random: &mut Random, number: u32) -> u32 {
    let wanted = 1 + number % 77;
    if layout(wanted).is_some() {
        return wanted;
    }
    let known: Vec<u32> = (1..78).filter(|number| layout(*number).is_some()).collect();
    random.pick(&known)
}

/// A V# somewhere in the memory that holds any bits, not aligned to anything.
fn buffer(random: &mut Random, number: u32, base: u64) -> [u32; 4] {
    let address = ANY_BITS + (base << 32) + u64::from(random.below(1 << 20));
    let stride = random.pick(&[0, 1, 2, 3, 4, 7, 12, 16, 20, 24, 36, 64, 100, 0x3fff]);
    let records = random.pick(&[0, 1, 3, 5, 17, 40, 4000, u32::MAX]);
    let selects = (0..4).fold(0, |selects, channel| {
        selects | random.pick(&[0, 1, 4, 5, 6, 7]) << (3 * channel)
    });
    let check = random.below(4) << 28;
    // No rule depends on the other bits: 19 to 22 and 24 to 27.
    let rest = random.below(1 << 30) & 0x0f78_0000;
    let word = check | rest | format(random, number) << 12 | selects;
    [
        address as u32,
        (address >> 32) as u32 | stride << 16,
        records,
        word,
    ]
}

fn store(memory: &mut BTreeMap<u64, u32>, address: u64, words: &[u32]) {
    let addresses = (address..).step_by(4);
    memory.extend(addresses.zip(words.iter().copied()));
}

/// `variant` goes through the format numbers; everything else is made up from it.
pub fn tables(variant: u32) -> Tables {
    let mut random = Random(u64::from(variant) << 8);
    let mut memory = BTreeMap::new();
    for number in 0..32 {
        let words = buffer(&mut random, variant + number, u64::from(number));
        store(&mut memory, BUFFERS + 16 * u64::from(number), &words);
    }
    for attribute in 0..4_u32 {
        let index = random.below(32);
        // A third of the words leave the V#'s format and component selects alone.
        let own = random.below(3) == 0;
        let format = format(&mut random, variant + attribute);
        let format = if own { 0 } else { format };
        let offset = random.pick(&[0, 1, 2, 3, 4, 12, 18, 4095]);
        let instance = random.below(2) * INSTANCE;
        let components = random.below(4) << 5;
        let above = random.below(32) << 27;
        let word = index | components | format << FORMAT_SHIFT | offset << OFFSET_SHIFT;
        let address = ATTRIBUTES + 4 * u64::from(attribute);
        store(&mut memory, address, &[word | instance | above]);
    }
    // A V# for the constants, the two tables, then the first vertex and instance.
    let pointer = |address: u64, random: &mut Random| {
        let low = address as u32 | random.below(4);
        [low, (address >> 32) as u32 | random.below(1 << 15) << 16]
    };
    let mut user_data = vec![0x4000, 1, 0x400, 0];
    user_data.extend(pointer(BUFFERS, &mut random));
    user_data.extend(pointer(ATTRIBUTES, &mut random));
    user_data.push(random.pick(&[0, 1, 5, 100, 0xffff_fffe]));
    user_data.push(random.pick(&[0, 2, 7, 0xffff_ffff]));
    Tables { user_data, memory }
}

/// What the draw works out, and whether all of its bindings fit in 32 bits.
pub fn evaluate(plan: &FetchPlan, tables: &Tables) -> Vec<FetchedBuffer> {
    let mut read = |address: u64| tables.memory.get(&address).copied();
    let buffers = plan.evaluate(&tables.user_data, &mut read);
    buffers.unwrap_or_else(|error| panic!("{error}"))
}

/// The program compiled for those buffers.
pub fn program(binary: &ShaderBinary, buffers: &[FetchedBuffer]) -> Program {
    let mut binary = binary.clone();
    binary.registers.buffer_shapes = buffers.iter().map(|buffer| buffer.shape).collect();
    Program::new(binary)
}

/// The world of one vertex. Each binding is the bytes the API says this vertex can reach, so
/// a read outside them fails. `None` when a reach does not fit in 32 bits.
pub fn world(
    seed: u64,
    tables: &Tables,
    buffers: &[FetchedBuffer],
    [vertex, instance]: [u32; 2],
) -> Option<World> {
    let mut world = World::new(seed, 0);
    world.user_data.clone_from(&tables.user_data);
    world.set.clone_from(&tables.memory);
    (world.vertex, world.instance) = (vertex, instance);
    for buffer in buffers {
        let reach = buffer.reach(&(vertex..=vertex), &(instance..=instance));
        let alignment = [4, 16, 64, 256][seed as usize % 4];
        let before = (buffer.address() % alignment) as u32;
        world.fetched.push(Fetched {
            buffer: buffer.clone(),
            before,
            bytes: FetchedBuffer::binding_bytes(before, reach.ok()?),
        });
    }
    Some(world)
}

/// The plan and the binary of a program with user data of the right length.
pub fn planned(binary: ShaderBinary) -> (FetchPlan, ShaderBinary) {
    let plan = fetch_plan(&binary).unwrap_or_else(|error| panic!("{error}"));
    (plan, binary)
}
