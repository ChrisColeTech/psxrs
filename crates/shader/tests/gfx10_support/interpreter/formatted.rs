//! `buffer_load_format_*`, byte by byte. The formats are LLVM's names for their numbers
//! (`llvm-mc -mcpu=gfx1013`, MTBUF), which list the fields from the highest bit down. The
//! numbers LLVM names but the references call reserved are left out.

use shader::gfx10::Instruction;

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
fn convert(field: u32, width: u32, number: &str) -> u32 {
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

impl Machine<'_> {
    pub fn formatted_load(&mut self, instruction: &Instruction, channels: usize) {
        let access = self.access(instruction);
        let word = access.word;
        let (widths, number) = layout(word >> 12 & 0x7f).expect("a format");
        let bytes = widths.iter().sum::<u32>() / 8;
        let in_range = access.in_range(0, bytes);
        let mut element = 0_u128;
        if in_range {
            for byte in 0..u64::from(bytes) {
                element |= u128::from(self.byte(access.address(0) + byte)) << (8 * byte);
            }
        }
        if !self.on() {
            return;
        }
        for channel in 0..channels {
            let value = match word >> (3 * channel) & 7 {
                0 => 0,
                1 if number.ends_with("INT") => 1,
                1 => 1.0_f32.to_bits(),
                select @ 4.. if in_range => {
                    let component = (select as usize - 4) % widths.len();
                    let below: u32 = widths[..component].iter().sum();
                    let width = widths[component];
                    let field = (element >> below) as u32 & (u32::MAX >> (32 - width));
                    convert(field, width, number)
                }
                4.. => 0,
                select => panic!("select {select}"),
            };
            self.vector[access.data + channel] = value;
        }
    }
}
