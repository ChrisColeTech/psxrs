//! `buffer_load_format_*`, byte by byte. The formats are LLVM's names for their numbers
//! (`llvm-mc -mcpu=gfx1013`, MTBUF), which list the fields from the highest bit down. The
//! numbers LLVM names but the references call reserved are left out.

use shader::gfx10::{Control, Instruction, Register};

use super::{Machine, half_to_float};

const NORMALIZED: &str = "UNORM SNORM USCALED SSCALED UINT SINT";
const NAMES: [(u32, &str, &str); 15] = [
    (1, "8", NORMALIZED),
    (7, "16", "UNORM SNORM USCALED SSCALED UINT SINT FLOAT"),
    (14, "8_8", NORMALIZED),
    (20, "32", "UINT SINT FLOAT"),
    (23, "16_16", "UNORM SNORM USCALED SSCALED UINT SINT FLOAT"),
    (36, "10_11_11", "FLOAT"),
    (43, "11_11_10", "FLOAT"),
    (44, "10_10_10_2", "UNORM SNORM"),
    (48, "10_10_10_2", "UINT SINT"),
    (50, "2_10_10_10", NORMALIZED),
    (56, "8_8_8_8", NORMALIZED),
    (62, "32_32", "UINT SINT FLOAT"),
    (
        65,
        "16_16_16_16",
        "UNORM SNORM USCALED SSCALED UINT SINT FLOAT",
    ),
    (72, "32_32_32", "UINT SINT FLOAT"),
    (75, "32_32_32_32", "UINT SINT FLOAT"),
];

/// The widths of a format's components, the first one first, and its number type.
pub fn layout(format: u32) -> Option<(Vec<u32>, &'static str)> {
    NAMES.iter().find_map(|(first, widths, numbers)| {
        let mut numbers = numbers.split(' ');
        let number = numbers.nth(format.checked_sub(*first)? as usize)?;
        let widths = widths.rsplit('_').map(|width| width.parse().expect("bits"));
        Some((widths.collect(), number))
    })
}

/// A float of `width` bits: a sign bit only when there are 16, and five exponent bits.
fn small_float(field: u32, width: u32) -> f32 {
    // With zeros below it, an unsigned fraction is the top of a 16-bit float's.
    match width {
        32 => f32::from_bits(field),
        16 => half_to_float(field),
        _ => half_to_float(field << (15 - width)),
    }
}

/// One component as its register gets it.
pub fn convert(field: u32, width: u32, number: &str) -> u32 {
    let signed = ((field << (32 - width)) as i32) >> (32 - width);
    let most = f64::from(u32::MAX >> (32 - width));
    let most_signed = f64::from(u32::MAX >> (33 - width));
    // A quotient of whole numbers this small never becomes a tie when it is first rounded
    // to 64 bits, so the result is rounded once.
    let float = match number {
        "UINT" => return field,
        "SINT" => return signed as u32,
        "UNORM" => (f64::from(field) / most) as f32,
        "SNORM" => (f64::from(signed) / most_signed).max(-1.0) as f32,
        "USCALED" => field as f32,
        "SSCALED" => signed as f32,
        "FLOAT" if width == 32 => return field,
        "FLOAT" => small_float(field, width),
        other => panic!("{other}"),
    };
    float.to_bits()
}

/// The 16-bit float nearest `value` (ties to even), by its bits.
fn to_half(value: f64) -> u32 {
    let sign = if value.is_sign_negative() { 0x8000 } else { 0 };
    let magnitude = value.abs();
    if magnitude == 0.0 {
        return sign;
    }
    if magnitude < 2f64.powi(-14) {
        return sign | (magnitude * 2f64.powi(24)).round_ties_even() as u32;
    }
    let mut exponent = magnitude.log2().floor() as i32;
    if 2f64.powi(exponent) > magnitude {
        exponent -= 1;
    }
    let mantissa = (magnitude / 2f64.powi(exponent) * 1024.0).round_ties_even() as u32;
    // A carry out of the fraction moves the exponent up: the sum does it.
    sign | ((((exponent + 15) as u32) << 10) + (mantissa - 1024))
}

/// One component as the 16 bits a D16 load gives: the references' conversions (rps5e
/// `convert.rs` `load_component_d16`, AnyPS5 `EmitD16FormatComponent`) written out in plain
/// arithmetic.
pub fn convert_half(field: u32, width: u32, number: &str) -> u32 {
    let signed = ((field << (32 - width)) as i32) >> (32 - width);
    let most = f64::from(u32::MAX >> (32 - width));
    let most_signed = f64::from(u32::MAX >> (33 - width));
    match number {
        "UINT" => field.min(0xffff),
        "SINT" => signed.clamp(-0x8000, 0x7fff) as u32 & 0xffff,
        "UNORM" => to_half(f64::from(field) / most),
        "SNORM" => to_half((f64::from(signed) / most_signed).max(-1.0)),
        "USCALED" => to_half(f64::from(field)),
        "SSCALED" => to_half(f64::from(signed)),
        "FLOAT" if width == 16 => field,
        "FLOAT" if width == 32 => to_half(f64::from(f32::from_bits(field))),
        "FLOAT" => field << (15 - width),
        other => panic!("{other}"),
    }
}

impl Machine<'_> {
    pub(super) fn byte(&self, address: u64) -> u32 {
        self.world.memory(address) >> (8 * (address & 3)) & 0xff
    }

    /// `half` is `Some(high)` for a D16 load: each channel a 16-bit value, two to a register,
    /// an odd channel at the end into one half of its register with the other as it was.
    pub fn formatted_load(
        &mut self,
        instruction: &Instruction,
        channels: usize,
        half: Option<bool>,
    ) {
        let Control::Buffer(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        assert!(control.index_enable && !control.offset_enable);
        let [index, resource, scalar] = instruction.sources.as_slice() else {
            panic!("{instruction:?}");
        };
        let first = Self::number(resource.register);
        let descriptor: [u32; 4] = std::array::from_fn(|word| self.scalar[first + word]);
        let [low, high, records, word] = descriptor;
        assert_eq!((high >> 31, word >> 23 & 1, word >> 30), (0, 0, 0));
        let (index, scalar) = (self.word(index), self.word(scalar));
        let (widths, number) = layout(word >> 12 & 0x7f).expect("a format");
        let bytes = u64::from(widths.iter().sum::<u32>() / 8);
        let stride = high >> 16 & 0x3fff;
        let end = u64::from(control.offset) + bytes;
        let in_range = match word >> 28 & 3 {
            0 => index < records && end <= u64::from(stride),
            1 => index < records,
            2 => records != 0,
            _ => u64::from(scalar) + end <= u64::from(records),
        };
        let base = u64::from(high & 0xffff) << 32 | u64::from(low);
        let step = index.wrapping_mul(stride).wrapping_add(scalar);
        let start = base + u64::from(step.wrapping_add(u32::from(control.offset)));
        let mut element = 0_u128;
        if in_range {
            for byte in 0..bytes {
                element |= u128::from(self.byte(start + byte)) << (8 * byte);
            }
        }
        let Register::Vgpr(data) = instruction.destination.expect("data").register else {
            panic!("{instruction:?}");
        };
        if !self.on() {
            return;
        }
        let mut values = Vec::new();
        for channel in 0..channels {
            let value = match word >> (3 * channel) & 7 {
                0 => 0,
                1 if number.ends_with("INT") => 1,
                1 if half.is_some() => 0x3c00,
                1 => 1.0_f32.to_bits(),
                select @ 4.. if in_range => {
                    let component = (select as usize - 4) % widths.len();
                    let below: u32 = widths[..component].iter().sum();
                    let width = widths[component];
                    let field = (element >> below) as u32 & (u32::MAX >> (32 - width));
                    match half {
                        Some(_) => convert_half(field, width, number),
                        None => convert(field, width, number),
                    }
                }
                4.. => 0,
                select => panic!("select {select}"),
            };
            values.push(value);
        }
        let data = usize::from(data);
        let Some(high) = half else {
            self.vector[data..data + channels].copy_from_slice(&values);
            return;
        };
        for (pair, values) in values.chunks(2).enumerate() {
            self.vector[data + pair] = match values {
                [low, upper] => low | upper << 16,
                [only] if high => self.vector[data + pair] & 0xffff | only << 16,
                [only] => self.vector[data + pair] & 0xffff_0000 | only,
                _ => unreachable!(),
            };
        }
    }
}
