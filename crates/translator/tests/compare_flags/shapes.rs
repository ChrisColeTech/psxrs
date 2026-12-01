//! Synthetic functions that compare floats and read the flags, made from a fixed seed. What
//! matters is the code around each compare, because the compiler builds it into the same
//! function: constants, address sums, stores, many live registers, several compares in a row,
//! branches, loops, and a call that can be inlined. Flags are only read where they are defined.
//!
//! `rsi` is the data (`data/compare_flags.c` has its layout), and nothing writes it.

use translator::{DecodedFunction, decode_function};

pub const START: u64 = 0x1000;
pub const COUNT: usize = 96;
/// The registers the code uses: `rax`, `rcx`, `rdx` and `r8` to `r11`. `rdi` counts a loop.
const REGISTERS: [u8; 7] = [0, 1, 2, 8, 9, 10, 11];
const VECTORS: u32 = 0x40;
const STORES: u32 = 0x80;
const CONDITIONS: u32 = 0x100;
const RESULTS: u32 = 0x200;
const LEAF_RESULT: u32 = 0x240;
/// `jb` and `jae` read only the carry, which `inc` and `dec` keep.
const CARRY: [u8; 2] = [2, 3];

pub struct Shape {
    pub name: String,
    pub start: u64,
    pub code: Vec<u8>,
}

struct Writer {
    seed: u64,
    start: u64,
    code: Vec<u8>,
    conditions: u32,
}

/// ModRM with `rsi` and a 32-bit displacement.
fn at(register: u8, displacement: u32) -> Vec<u8> {
    let mut bytes = vec![0x86 | (register & 7) << 3];
    bytes.extend(displacement.to_le_bytes());
    bytes
}

/// REX.W with the register and the rm field's top bits.
fn rex(register: u8, rm: u8) -> u8 {
    0x48 | (register >> 3) << 2 | rm >> 3
}

fn registers(register: u8, rm: u8) -> u8 {
    0xc0 | (register & 7) << 3 | (rm & 7)
}

impl Writer {
    fn below(&mut self, limit: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        ((self.seed >> 32) % u64::from(limit)) as u32
    }

    fn register(&mut self) -> u8 {
        REGISTERS[self.below(7) as usize]
    }

    fn put(&mut self, parts: &[&[u8]]) {
        self.code.extend(parts.concat());
    }

    /// An instruction that changes no flags. The compiler often makes one that does.
    fn neutral(&mut self) {
        let (to, from) = (self.register(), self.register());
        let value = self.below(0x7fff_ffff);
        match self.below(5) {
            // mov r64,imm64
            0 => {
                let wide = u64::from(value) | 0x1_4000_0000;
                self.put(&[&[rex(0, to), 0xb8 | (to & 7)], &wide.to_le_bytes()]);
            }
            // lea r64,[r64+disp32]
            1 | 2 => {
                let modrm = registers(to, from) & 0x3f | 0x80;
                self.put(&[&[rex(to, from), 0x8d, modrm], &value.to_le_bytes()]);
            }
            // mov [rsi+disp32],r64
            3 => {
                let place = STORES + 8 * self.below(16);
                self.put(&[&[rex(from, 0), 0x89], &at(from, place)]);
            }
            // mov r64,r64
            _ => self.put(&[&[rex(from, to), 0x89, registers(from, to)]]),
        }
    }

    /// An addition, subtraction, exclusive or, or shift, which changes the flags.
    fn arithmetic(&mut self) {
        let (to, from) = (self.register(), self.register());
        match self.below(4) {
            0 => self.put(&[&[rex(from, to), 0x01, registers(from, to)]]),
            1 => self.put(&[&[rex(from, to), 0x29, registers(from, to)]]),
            2 => self.put(&[&[rex(from, to), 0x31, registers(from, to)]]),
            _ => self.put(&[&[rex(0, to), 0xc1, registers(4, to), 5]]),
        }
    }

    /// `ucomiss`, `comiss`, `ucomisd` or `comisd`, of two registers or a register and memory.
    fn compare(&mut self) {
        let (kind, left, right) = (self.below(4), self.below(4) as u8, self.below(4));
        let prefix: &[u8] = if kind < 2 { &[] } else { &[0x66] };
        let code = [0x0f, 0x2e | (kind & 1) as u8];
        if self.below(3) == 0 {
            self.put(&[prefix, &code, &at(left, VECTORS + 16 * right)]);
        } else {
            self.put(&[prefix, &code, &[registers(left, right as u8)]]);
        }
    }

    /// `setcc` to memory, `cmovcc`, or `jcc` over instructions that keep the flags.
    fn read(&mut self, carry_only: bool) {
        let condition = match carry_only {
            true => CARRY[self.below(2) as usize],
            false => self.below(16) as u8,
        };
        match self.below(3) {
            0 => {
                let place = CONDITIONS + self.conditions;
                self.conditions += 1;
                self.put(&[&[0x0f, 0x90 | condition], &at(0, place)]);
            }
            1 => {
                let (to, from) = (self.register(), self.register());
                self.put(&[&[rex(to, from), 0x0f, 0x40 | condition, registers(to, from)]]);
            }
            _ => {
                self.put(&[&[0x70 | condition, 0]]);
                let after = self.code.len();
                self.neutral();
                self.neutral();
                self.code[after - 1] = (self.code.len() - after) as u8;
            }
        }
    }

    /// Neutral code, a compare, more neutral code, the reads, and arithmetic after them.
    fn block(&mut self) {
        for _ in 0..self.below(4) {
            self.neutral();
        }
        self.compare();
        for _ in 0..self.below(5) {
            self.neutral();
        }
        let carry_only = self.below(4) == 0;
        if carry_only {
            // inc or dec
            let (which, register) = (self.below(2) as u8, self.register());
            self.put(&[&[rex(0, register), 0xff, registers(which, register)]]);
        }
        for _ in 0..=self.below(3) {
            self.read(carry_only);
        }
        for _ in 0..self.below(3) {
            self.arithmetic();
        }
    }

    fn call_leaf(&mut self) {
        let next = self.start + self.code.len() as u64 + 5;
        let distance = (START as i64 - next as i64) as i32;
        self.put(&[&[0xe8], &distance.to_le_bytes()]);
    }
}

/// The function the others call: ucomiss xmm2,xmm3; setb [rsi+LEAF_RESULT]; ret.
fn leaf() -> Shape {
    let store = at(0, LEAF_RESULT);
    let code = [&[0x0f, 0x2e, 0xd3, 0x0f, 0x92], store.as_slice(), &[0xc3]].concat();
    Shape {
        name: "leaf".to_owned(),
        start: START,
        code,
    }
}

fn shape(index: usize, start: u64) -> Shape {
    let seed = 0x9e37_79b9_7f4a_7c15 ^ (index as u64 + 1) << 20;
    let mut writer = Writer {
        seed,
        start,
        code: Vec::new(),
        conditions: 0,
    };
    for (place, register) in (0u32..).zip(REGISTERS) {
        writer.put(&[&[rex(register, 0), 0x8b], &at(register, 8 * place)]);
    }
    for vector in 0..4 {
        let place = VECTORS + 16 * u32::from(vector);
        writer.put(&[&[0x0f, 0x10], &at(vector, place)]); // movups
    }
    let (loops, calls) = (index % 3 == 1, index % 4 == 2);
    if loops {
        writer.put(&[&[0xbf, 3, 0, 0, 0]]); // mov edi,3
    }
    let top = writer.code.len();
    for _ in 0..4 + writer.below(7) {
        writer.block();
        if calls && writer.below(2) == 0 {
            writer.call_leaf();
        }
    }
    if loops {
        writer.put(&[&[0xff, 0xcf, 0x0f, 0x85]]); // dec edi; jnz top
        let distance = top as i32 - (writer.code.len() as i32 + 4);
        writer.put(&[&distance.to_le_bytes()]);
    }
    for (place, register) in (0u32..).zip(REGISTERS) {
        let stored = at(register, RESULTS + 8 * place);
        writer.put(&[&[rex(register, 0), 0x89], &stored]);
    }
    writer.put(&[&[0xc3]]);
    Shape {
        name: format!("{index}, loop {loops}, call {calls}"),
        start,
        code: writer.code,
    }
}

/// The called function, then the others, one after another in one image.
pub fn shapes() -> Vec<Shape> {
    let mut made = vec![leaf()];
    for index in 0..COUNT {
        let last = &made[index];
        let start = (last.start + last.code.len() as u64).next_multiple_of(16);
        made.push(shape(index, start));
    }
    made
}

pub fn decoded(shapes: &[Shape]) -> Vec<DecodedFunction> {
    let decode = |it: &Shape| {
        let end = it.start + it.code.len() as u64;
        decode_function(&it.name, &it.code, it.start, end).unwrap()
    };
    shapes.iter().map(decode).collect()
}
