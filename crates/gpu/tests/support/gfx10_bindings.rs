//! What a draw binds for a program with formatted loads, from user data and memory. The
//! renderer has to do the same (docs/waves/RDNA.md, "What a draw must supply").

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use shader::{CompiledShader, FetchPlan, FetchedBuffer, FetchedWord, ShaderBinary, WordPath};

use crate::gfx10_device::Bindings;
use crate::services::renderer::request::Bound;

/// Where a binding starts, as a device with this offset alignment needs it.
const ALIGNMENT: u64 = 64;
/// What memory holds where a test put nothing.
const POISON: u8 = 0xcc;

/// Guest memory, by byte.
#[derive(Clone, Default)]
pub struct Memory(BTreeMap<u64, u8>);

impl Memory {
    pub fn put(&mut self, address: u64, bytes: &[u8]) {
        self.0.extend((address..).zip(bytes.iter().copied()));
    }

    pub fn put_words(&mut self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.put(address, &bytes);
    }

    /// A dword, when the test put one there.
    fn dword(&self, address: u64) -> Option<u32> {
        let byte = |index| self.0.get(&(address + index)).copied();
        Some(u32::from_le_bytes([byte(0)?, byte(1)?, byte(2)?, byte(3)?]))
    }

    pub fn bytes(&self, address: u64, count: u32) -> Vec<u8> {
        let addresses = address..address + u64::from(count);
        let byte = |address| self.0.get(&address).copied().unwrap_or(POISON);
        addresses.map(byte).collect()
    }
}

pub struct Vertices {
    pub plan: FetchPlan,
    pub binary: ShaderBinary,
}

impl Vertices {
    /// The draw's loads, and the program compiled for their shapes.
    pub fn compile(
        &self,
        memory: &Memory,
        user_data: &[u32],
    ) -> (Vec<FetchedBuffer>, CompiledShader) {
        let buffers = self.plan.evaluate(user_data, &mut |at| memory.dword(at));
        let buffers = buffers.unwrap_or_else(|error| panic!("{error}"));
        let mut binary = self.binary.clone();
        binary.registers.buffer_shapes = buffers.iter().map(|buffer| buffer.shape).collect();
        let program = shader::compile(&binary).unwrap_or_else(|error| panic!("{error}"));
        (buffers, program)
    }
}

/// A draw word: user data, or a word behind one pointer in it.
fn word(memory: &Memory, user_data: &[u32], location: &WordPath) -> u32 {
    let register = usize::from(location.register);
    match location.hops.as_slice() {
        [] => user_data[register],
        [dword] => {
            let base = u64::from(user_data[register + 1]) << 32 | u64::from(user_data[register]);
            let address = base + 4 * u64::from(*dword);
            memory.dword(address).expect("a mapped word")
        }
        hops => panic!("{hops:?}"),
    }
}

/// The formatted loads' memory and the word block. `vertices` and `instances` are the values
/// `VertexIndex` and `InstanceIndex` take in the draw.
pub fn bindings(
    program: &CompiledShader,
    buffers: &[FetchedBuffer],
    (memory, user_data): (&Memory, &[u32]),
    vertices: &RangeInclusive<u32>,
    instances: &RangeInclusive<u32>,
) -> Bindings {
    let plan = &program.resources;
    let mut block = vec![0; plan.words.len() + plan.fetched.len() * FetchedWord::COUNT];
    for planned in &plan.words {
        block[planned.index as usize] = word(memory, user_data, &planned.location);
    }
    let mut bindings = Bindings::new();
    for planned in &plan.fetched {
        let buffer = &buffers[planned.load as usize];
        let before = (buffer.address() % ALIGNMENT) as u32;
        let reach = buffer.reach(vertices, instances).expect("a small reach");
        let count = FetchedBuffer::binding_bytes(before, reach);
        let bytes = memory.bytes(buffer.address() - u64::from(before), count);
        bindings.push((planned.binding, Bound::Storage(bytes.into())));
        let first = planned.first_word as usize;
        let words = buffer.words(before).expect("its words");
        block[first..first + words.len()].copy_from_slice(&words);
    }
    if let Some(binding) = plan.words_binding {
        let bytes = block.iter().flat_map(|word| word.to_le_bytes()).collect();
        bindings.push((binding, Bound::Words(bytes)));
    }
    bindings
}
