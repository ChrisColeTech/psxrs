//! Buffer addresses and ranges, dword accesses, and formatted stores, byte by byte. What the
//! lane stores is kept apart from the world's memory, which no load here reads afterwards.

use shader::gfx10::{Control, Instruction, Operand, Register};

use super::Machine;
use super::formatted::layout;

/// The operands of one access, and the fields of its V#.
pub(super) struct Access {
    base: u64,
    stride: u32,
    records: u32,
    /// The V#'s last word.
    pub word: u32,
    index: u32,
    /// The instruction's offset and the vector register's.
    offset: u32,
    scalar: u32,
    /// The first data register.
    pub data: usize,
}

impl Access {
    /// Whether `bytes` bytes, `extra` bytes into the access, are in range.
    pub fn in_range(&self, extra: u32, bytes: u32) -> bool {
        let start = u64::from(self.offset.wrapping_add(extra));
        let end = start + u64::from(bytes);
        let (records, scalar) = (u64::from(self.records), u64::from(self.scalar));
        match self.word >> 28 & 3 {
            0 => self.index < self.records && end <= u64::from(self.stride),
            1 => self.index < self.records,
            2 => self.records != 0,
            _ => scalar + end <= records,
        }
    }

    /// How many bytes from the V#'s address byte `extra` of the access is.
    fn distance(&self, extra: u32) -> u32 {
        let record = self.index.wrapping_mul(self.stride);
        let inside = self.offset.wrapping_add(self.scalar).wrapping_add(extra);
        record.wrapping_add(inside)
    }

    pub fn address(&self, extra: u32) -> u64 {
        self.base + u64::from(self.distance(extra))
    }
}

/// A float as one of `width` bits with five exponent bits, and a sign only when there are 16,
/// on the side of zero.
fn small_float(bits: u32, width: u32) -> u32 {
    let signed = width == 16;
    let fraction_bits = width - 5 - u32::from(signed);
    let infinity = 31 << fraction_bits;
    let value = f32::from_bits(bits);
    let sign = if signed { bits >> 31 << 15 } else { 0 };
    if value.is_nan() {
        let top = (bits & 0x7f_ffff) >> (23 - fraction_bits);
        return sign | infinity | top.max(u32::from(top == 0));
    }
    if !signed && bits >> 31 == 1 {
        return 0;
    }
    if value.is_infinite() {
        return sign | infinity;
    }
    let magnitude = f64::from(value.abs());
    let steps = f64::from(1 << fraction_bits);
    let largest = (2.0 - 1.0 / steps) * 32768.0;
    let number = if magnitude >= largest {
        infinity - 1
    } else if magnitude < 2.0_f64.powi(-14) {
        (magnitude * 2.0_f64.powi(14) * steps) as u32
    } else {
        let exponent = (magnitude.to_bits() >> 52) as i32 - 1023;
        let fraction = (magnitude / 2.0_f64.powi(exponent) - 1.0) * steps;
        ((exponent + 15) as u32) << fraction_bits | fraction as u32
    };
    sign | number
}

/// One register as a component's bits. The scaled formats store what the normalized ones do.
pub fn stored(bits: u32, width: u32, number: &str) -> u32 {
    if width == 32 {
        return bits;
    }
    let mask = (1 << width) - 1;
    let value = f32::from_bits(bits);
    // A product of 24 bits and at most 16 is exact in 64-bit floats, so this rounds once.
    let scaled = |least: f64, most: u32| {
        let held = f64::from(value).clamp(least, 1.0);
        let rounded = (held * f64::from(most)).round_ties_even();
        if value.is_nan() { 0 } else { rounded as i32 }
    };
    let least = -(1_i32 << (width - 1));
    match number {
        "UINT" => bits.min(mask),
        "SINT" => (bits as i32).clamp(least, -least - 1) as u32 & mask,
        "UNORM" | "USCALED" => scaled(0.0, mask) as u32,
        "SNORM" | "SSCALED" => scaled(-1.0, mask >> 1) as u32 & mask,
        "FLOAT" => small_float(bits, width),
        other => panic!("{other}"),
    }
}

impl Machine<'_> {
    pub(super) fn access(&self, instruction: &Instruction) -> Access {
        let Control::Buffer(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        let vector = |operand: &Operand| match operand.register {
            Register::Vgpr(number) => usize::from(number),
            other => panic!("{other:?}"),
        };
        let mut sources = instruction.sources.iter();
        let data = instruction.destination.as_ref();
        let data = data.or_else(|| sources.next()).expect("data");
        let mut addresses = Vec::new();
        if control.index_enable || control.offset_enable {
            let first = vector(sources.next().expect("an address"));
            addresses = self.vector[first..first + 2].to_vec();
        }
        let resource = sources.next().expect("a V#");
        let scalar = self.word(sources.next().expect("a scalar offset"));
        let first = Self::number(resource.register);
        let [low, high, records, word] = std::array::from_fn(|word| self.scalar[first + word]);
        assert_eq!((high >> 31, word >> 23 & 1, word >> 30), (0, 0, 0));
        let mut addresses = addresses.into_iter();
        let index = control.index_enable.then(|| addresses.next().expect("one"));
        let offset = control
            .offset_enable
            .then(|| addresses.next().expect("one"));
        Access {
            base: u64::from(high & 0xffff) << 32 | u64::from(low),
            stride: high >> 16 & 0x3fff,
            records,
            word,
            index: index.unwrap_or(0),
            offset: offset.unwrap_or(0).wrapping_add(control.offset.into()),
            scalar,
            data: vector(data),
        }
    }

    pub(super) fn byte(&self, address: u64) -> u32 {
        self.world.memory(address) >> (8 * (address & 3)) & 0xff
    }

    /// Each dword is on its own, and starts at a whole dword from the V#'s address.
    pub fn buffer_dwords(&mut self, instruction: &Instruction, count: usize, stores: bool) {
        let access = self.access(instruction);
        for number in 0..count {
            let extra = 4 * number as u32;
            let register = access.data + number;
            let in_range = access.in_range(extra, 4);
            let start = access.base + u64::from(access.distance(extra) & !3);
            if !self.on() {
                continue;
            }
            if !stores {
                let bytes = (0..4).map(|byte| self.byte(start + byte) << (8 * byte));
                let word = bytes.fold(0, |word, byte| word | byte);
                self.loaded
                    .push((register, if in_range { word } else { 0 }));
            } else if in_range {
                let bytes = self.vector[register].to_le_bytes();
                self.writes.extend((start..).zip(bytes));
            }
        }
        for (register, word) in std::mem::take(&mut self.loaded) {
            self.vector[register] = word;
        }
    }

    /// Stores every component of the format. The instruction gives the first `channels`.
    pub fn formatted_store(&mut self, instruction: &Instruction, channels: usize) {
        let access = self.access(instruction);
        let (widths, number) = layout(access.word >> 12 & 0x7f).expect("a format");
        let bytes = widths.iter().sum::<u32>() / 8;
        let (mut element, mut below) = (0_u128, 0);
        for (component, width) in widths.iter().enumerate() {
            if component < channels {
                let register = self.vector[access.data + component];
                element |= u128::from(stored(register, *width, number)) << below;
            }
            below += width;
        }
        if self.on() && access.in_range(0, bytes) {
            let stored = element.to_le_bytes().into_iter().take(bytes as usize);
            self.writes.extend((access.address(0)..).zip(stored));
        }
    }
}
