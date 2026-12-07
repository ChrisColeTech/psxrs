//! `tbuffer_load_format_*`, byte by byte. The format is the instruction's; channel `c` is
//! component `c` and a channel past the format's last is 0, whatever the V#'s selects (rps5e
//! `interp/buffer.rs` `format_source`, AnyPS5 `SpirvRuntimeBuffer.cpp`). The address is the
//! index times the stride, plus the offset register, the scalar offset and the instruction's
//! offset; the range check is the V#'s, as rps5e's `buffer_in_bounds` reads the ISA.

use shader::gfx10::{Control, Instruction, Register};

use super::Machine;
use super::formatted::{convert, layout};

/// What `buffer_load_format_*` and `tbuffer_load_format_*` share; the letters after it are the
/// channels.
pub(super) const FORMAT: &str = "buffer_load_format_";

impl Machine<'_> {
    /// Either class of formatted load, by its mnemonic.
    pub fn format_load(&mut self, instruction: &Instruction, name: &str) {
        let (class, letters) = name.split_once(FORMAT).expect("a formatted load");
        let Control::Buffer(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        match class {
            "" if letters.starts_with("d16_") => {
                let channels = letters.trim_start_matches("d16_").trim_start_matches("hi_");
                let high = letters.starts_with("d16_hi_");
                self.formatted_load(instruction, channels.len(), Some(high));
            }
            "" => self.formatted_load(instruction, letters.len(), None),
            _ => self.typed_load(instruction, letters.len(), control.format),
        }
    }

    /// `buffer_load_ubyte`, `_sbyte`, `_ushort` and `_sshort`: one byte or two, zero- or
    /// sign-extended (the ISA's text), which is what a one-channel `8_UINT`, `8_SINT`,
    /// `16_UINT` or `16_SINT` element reads.
    pub fn small_load(&mut self, instruction: &Instruction, name: &str) {
        let format = match name {
            "buffer_load_ubyte" => 5,
            "buffer_load_sbyte" => 6,
            "buffer_load_ushort" => 11,
            "buffer_load_sshort" => 12,
            // A dword is a one-channel `32_UINT` element.
            _ => 20,
        };
        self.typed_load(instruction, 1, format);
    }

    fn typed_load(&mut self, instruction: &Instruction, channels: usize, format: u8) {
        let Control::Buffer(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        // MUBUF lists no address when neither is enabled.
        let (address, resource, scalar) = match instruction.sources.as_slice() {
            [address, resource, scalar] => (address.register, resource, scalar),
            [resource, scalar] => (Register::Vgpr(0), resource, scalar),
            _ => panic!("{instruction:?}"),
        };
        let Register::Vgpr(address) = address else {
            panic!("{instruction:?}");
        };
        let first = Self::number(resource.register);
        let [low, high, records, word]: [u32; 4] =
            std::array::from_fn(|word| self.scalar[first + word]);
        assert_eq!((high >> 31, word >> 23 & 1, word >> 30), (0, 0, 0));
        let register = |number: u8| self.vector[usize::from(number)];
        let index = if control.index_enable {
            register(address)
        } else {
            0
        };
        let moved = address + u8::from(control.index_enable);
        let offset = if control.offset_enable {
            register(moved)
        } else {
            0
        };
        let offset = offset.wrapping_add(u32::from(control.offset));
        let scalar = self.word(scalar);
        let (widths, number) = layout(u32::from(format)).expect("a format");
        let bytes = u64::from(widths.iter().sum::<u32>() / 8);
        let stride = high >> 16 & 0x3fff;
        let end = u64::from(offset) + bytes;
        let in_range = match word >> 28 & 3 {
            0 => index < records && end <= u64::from(stride),
            1 => index < records,
            2 => records != 0,
            _ => scalar <= records && end <= u64::from(records - scalar),
        };
        let base = u64::from(high & 0xffff) << 32 | u64::from(low);
        let step = index.wrapping_mul(stride).wrapping_add(offset);
        let start = base + u64::from(step.wrapping_add(scalar));
        let mut element = 0_u128;
        for byte in 0..bytes {
            element |= u128::from(self.byte(start + byte)) << (8 * byte);
        }
        let Register::Vgpr(data) = instruction.destination.expect("data").register else {
            panic!("{instruction:?}");
        };
        if !self.on() {
            return;
        }
        for channel in 0..channels {
            let value = match widths.get(channel) {
                Some(width) if in_range => {
                    let below: u32 = widths[..channel].iter().sum();
                    let field = (element >> below) as u32 & (u32::MAX >> (32 - width));
                    convert(field, *width, number)
                }
                _ => 0,
            };
            self.vector[usize::from(data) + channel] = value;
        }
    }
}
