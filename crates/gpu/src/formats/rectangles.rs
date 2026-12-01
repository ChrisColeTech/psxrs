//! The geometry module that makes rectangles out of a rectangle list's vertices. The list has
//! three vertices for each rectangle. The hardware makes the fourth corner, so the vertex
//! program never runs for it, and what the program would give there doesn't matter.
//!
//! The corner is the vertex whose two edges run along x and along y. The fourth vertex is the
//! other two added together less the corner, **for the position and for every attribute**.
//! reference-matched: rps5e `ps5gpu/src/pipeline/rectlist.rs:5-19,260-297` and AnyPS5
//! `shader/recompiler/SpirvBackend/src/RectListShaders.cpp:94-138,163-167`, which do this in
//! tessellation stages.
//!
//! **They differ when there isn't exactly one corner, or the three w aren't equal and above 0:**
//! AnyPS5 drops the rectangle and rps5e draws it. This module emits nothing then, and the
//! device counts what was emitted, so the draw stops by name.
//!
//! The numbers are SPIR-V's own (Khronos SPIR-V 1.x, section 3).

use crate::constants::SPIRV_MAGIC;

const VERSION: u32 = 0x0001_0300;
const INPUT: u32 = 1;
const OUTPUT: u32 = 3;

// The ids that have a fixed number; the rest follow them.
const MAIN: u32 = 1;
const VOID: u32 = 2;
const FUNCTION: u32 = 3;
const FLOAT: u32 = 4;
const VECTOR: u32 = 5;
const INT: u32 = 6;
const BOOL: u32 = 7;
/// The integers 0 to 3.
const NUMBERS: u32 = 8;
const ONE: u32 = 12;
const MINUS_ONE: u32 = 13;
const ZERO: u32 = 14;
const VECTORS: u32 = 15;
const INPUT_VECTORS: u32 = 16;
const INPUT_VECTOR: u32 = 17;
const OUTPUT_VECTOR: u32 = 18;
const FIRST_FREE: u32 = 19;

struct Module {
    words: Vec<u32>,
    next: u32,
}

impl Module {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn add(&mut self, opcode: u32, operands: &[u32]) {
        self.words.push((operands.len() as u32 + 1) << 16 | opcode);
        self.words.extend(operands);
    }

    /// An instruction with a result of type `ty`.
    fn value(&mut self, opcode: u32, ty: u32, operands: &[u32]) -> u32 {
        let id = self.id();
        self.add(opcode, &[&[ty, id], operands].concat());
        id
    }

    /// Vertex `index` (an id) of an input.
    fn load(&mut self, input: u32, index: u32) -> u32 {
        let place = self.value(65, INPUT_VECTOR, &[input, index]);
        self.value(61, VECTOR, &[place])
    }

    /// The module's head, with its inputs and outputs: the position, then each attribute.
    fn head(locations: &[u32]) -> (Self, Vec<(u32, u32)>) {
        let mut module = Self {
            words: vec![SPIRV_MAGIC, VERSION, 0, 0, 0],
            next: FIRST_FREE,
        };
        let pairs: Vec<(u32, u32)> = (0..=locations.len())
            .map(|_| (module.id(), module.id()))
            .collect();
        for capability in [1, 2] {
            module.add(17, &[capability]);
        }
        module.add(14, &[0, 1]);
        let mut entry = vec![3, MAIN];
        entry.extend([u32::from_le_bytes(*b"main"), 0]);
        entry.extend(pairs.iter().flat_map(|(input, output)| [*input, *output]));
        module.add(15, &entry);
        // One invocation, triangles in, a strip out.
        for mode in [&[0, 1][..], &[22], &[29], &[26, 4]] {
            module.add(16, &[&[MAIN], mode].concat());
        }
        for (index, (input, output)) in pairs.iter().enumerate() {
            // The first is the built-in position, the others have locations.
            let decoration = match index {
                0 => [11, 0],
                index => [30, locations[index - 1]],
            };
            for variable in [*input, *output] {
                module.add(71, &[variable, decoration[0], decoration[1]]);
            }
        }
        module.types();
        for (input, output) in &pairs {
            module.add(59, &[INPUT_VECTORS, *input, INPUT]);
            module.add(59, &[OUTPUT_VECTOR, *output, OUTPUT]);
        }
        (module, pairs)
    }

    fn types(&mut self) {
        self.add(19, &[VOID]);
        self.add(33, &[FUNCTION, VOID]);
        self.add(22, &[FLOAT, 32]);
        self.add(23, &[VECTOR, FLOAT, 4]);
        self.add(21, &[INT, 32, 1]);
        self.add(20, &[BOOL]);
        for number in 0..4 {
            self.add(43, &[INT, NUMBERS + number, number]);
        }
        for (id, value) in [(ONE, 1.0_f32), (MINUS_ONE, -1.0), (ZERO, 0.0)] {
            self.add(43, &[FLOAT, id, value.to_bits()]);
        }
        self.add(28, &[VECTORS, VECTOR, NUMBERS + 3]);
        self.add(32, &[INPUT_VECTORS, INPUT, VECTORS]);
        self.add(32, &[INPUT_VECTOR, INPUT, VECTOR]);
        self.add(32, &[OUTPUT_VECTOR, OUTPUT, VECTOR]);
    }

    /// Whether each vertex is the corner, and whether the rectangle is one to draw.
    fn corners(&mut self, position: u32) -> ([u32; 3], u32) {
        let points = [0, 1, 2].map(|vertex| self.load(position, NUMBERS + vertex));
        let channels = points.map(|point| [0, 1, 3].map(|at| self.value(81, FLOAT, &[point, at])));
        // Whether vertex i and the next one have the same x, and the same y.
        let same = [0, 1, 2].map(|i| {
            let (this, next) = (channels[i], channels[(i + 1) % 3]);
            [0, 1].map(|at| self.value(180, BOOL, &[this[at], next[at]]))
        });
        let corners = [0, 1, 2].map(|i| {
            let (next, last) = (same[i], same[(i + 2) % 3]);
            let first = self.value(167, BOOL, &[next[0], last[1]]);
            let second = self.value(167, BOOL, &[next[1], last[0]]);
            self.value(166, BOOL, &[first, second])
        });
        let mut count = NUMBERS;
        for corner in corners {
            let one = self.value(169, INT, &[corner, NUMBERS + 1, NUMBERS]);
            count = self.value(128, INT, &[count, one]);
        }
        let mut valid = self.value(170, BOOL, &[count, NUMBERS + 1]);
        let [first, others @ ..] = channels.map(|channel| channel[2]);
        let mut checks = vec![self.value(186, BOOL, &[first, ZERO])];
        checks.extend(others.map(|other| self.value(180, BOOL, &[first, other])));
        for check in checks {
            valid = self.value(167, BOOL, &[valid, check]);
        }
        (corners, valid)
    }
}

/// The module for a vertex program whose attributes (four floats each) have these locations.
pub fn module(locations: &[u32]) -> Vec<u32> {
    let (mut module, pairs) = Module::head(locations);
    let (body, draw, end) = (module.id(), module.id(), module.id());
    module.add(54, &[VOID, MAIN, 0, FUNCTION]);
    module.add(248, &[body]);
    let (corners, valid) = module.corners(pairs[0].0);
    module.add(247, &[end, 0]);
    module.add(250, &[valid, draw, end]);
    module.add(248, &[draw]);
    let weights = corners.map(|corner| module.value(169, FLOAT, &[corner, MINUS_ONE, ONE]));
    let first = module.value(169, INT, &[corners[2], NUMBERS + 2, NUMBERS]);
    let first = module.value(169, INT, &[corners[1], NUMBERS + 1, first]);
    // The corner, the two beside it, then the fourth vertex: as a strip, both halves.
    for vertex in 0..3 {
        let next = module.value(128, INT, &[first, NUMBERS + vertex]);
        let index = module.value(139, INT, &[next, NUMBERS + 3]);
        for (input, output) in &pairs {
            let value = module.load(*input, index);
            module.add(62, &[*output, value]);
        }
        module.add(218, &[]);
    }
    for (input, output) in &pairs {
        let parts = [0, 1, 2].map(|vertex| {
            let value = module.load(*input, NUMBERS + vertex);
            module.value(142, VECTOR, &[value, weights[vertex as usize]])
        });
        let sum = module.value(129, VECTOR, &[parts[0], parts[1]]);
        let sum = module.value(129, VECTOR, &[sum, parts[2]]);
        module.add(62, &[*output, sum]);
    }
    module.add(218, &[]);
    module.add(219, &[]);
    module.add(249, &[end]);
    module.add(248, &[end]);
    module.add(253, &[]);
    module.add(56, &[]);
    module.words[3] = module.next;
    module.words
}
