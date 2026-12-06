use shader::gfx10::{Control, Instruction, Operand, Register, SdwaSelect, SdwaUnused};

use super::float::{self, combine, flushed, half_toward_zero, normalized};
use super::vector_more as more;
use super::{EXEC, Machine};

/// A source with its modifiers: the absolute value first, then the sign.
fn modified(operand: &Operand, mut word: u32) -> u32 {
    if operand.absolute {
        word &= 0x7fff_ffff;
    }
    if operand.negate {
        word ^= 0x8000_0000;
    }
    word
}

/// Whether an operation reads its sources as floats and so flushes their denormals. A move or
/// a select passes bits on, and the conversions to integers lose a denormal anyway, apart
/// from the one that takes the floor.
fn reads_floats(name: &str) -> bool {
    name == "v_cvt_flr_i32_f32"
        || (name.starts_with("v_cmp") && name.ends_with("_f32") && !name.contains("class"))
        || float::unary(name, 0.0).is_some()
        || combine(name, [0.0; 3], false).is_some()
}

/// A byte's or word's place in a register and its width.
fn field(part: SdwaSelect) -> Option<(u32, u32)> {
    match part {
        SdwaSelect::Byte(byte) => Some((8 * u32::from(byte), 8)),
        SdwaSelect::Word(half) => Some((16 * u32::from(half), 16)),
        SdwaSelect::Dword => None,
    }
}

/// SDWA: the source's selected part, moved to the low bits and extended with its sign
/// (`sext`) or with zeros. The modifiers then act on that word.
pub(super) fn selected(instruction: &Instruction, index: usize, word: u32) -> u32 {
    let Control::Sdwa(control) = instruction.control else {
        return word;
    };
    let part = control.sources.get(index).copied().flatten();
    let Some((shift, width)) = part.and_then(field) else {
        return word;
    };
    let low = word >> shift & ((1 << width) - 1);
    let sign = control.sign[index] && low >> (width - 1) != 0;
    if sign { low | !0 << width } else { low }
}

/// SDWA: the result in its part of the destination; the other bits are zero, the part's sign,
/// or the old bits.
pub(super) fn placed(instruction: &Instruction, old: u32, word: u32) -> u32 {
    let Control::Sdwa(control) = instruction.control else {
        return word;
    };
    let Some((part, unused)) = control.destination else {
        return word;
    };
    let Some((shift, width)) = field(part) else {
        return word;
    };
    let mask = ((1_u32 << width) - 1) << shift;
    let value = word << shift & mask;
    match unused {
        SdwaUnused::Pad => value,
        SdwaUnused::Preserve => old & !mask | value,
        SdwaUnused::SignExtend if word >> (width - 1) & 1 != 0 => value | !0 << (shift + width),
        SdwaUnused::SignExtend => value,
    }
}

/// The result's scale and clamp, from either long form.
pub(super) fn result(instruction: &Instruction, word: u32) -> u32 {
    let (output, clamp) = match instruction.control {
        Control::Output { output, clamp, .. } => (output, clamp),
        Control::Sdwa(control) => (control.output, control.clamp),
        _ => (0, false),
    };
    if output == 0 && !clamp {
        return word;
    }
    let mut value = f32::from_bits(word) * [1.0, 2.0, 4.0, 0.5][usize::from(output)];
    if clamp {
        value = if value > 0.0 { value.min(1.0) } else { 0.0 };
    }
    value.to_bits()
}

fn compare(name: &str, a: u32, b: u32) -> bool {
    let (x, y) = (f32::from_bits(a), f32::from_bits(b));
    match name {
        "lt_f32" => x < y,
        "gt_f32" => x > y,
        "ge_f32" => x >= y,
        "eq_f32" => x == y,
        // True when either is NaN.
        "neq_f32" => x != y,
        "eq_u32" => a == b,
        "ne_u32" => a != b,
        "le_u32" => a <= b,
        "gt_u32" => a > b,
        other => more::compare(other, a, b).unwrap_or_else(|| panic!("compare {other}")),
    }
}

fn integer(name: &str, [a, b, c]: [u32; 3]) -> u32 {
    let x = f32::from_bits(a);
    let pair = |low: u32, high: u32| low & 0xffff | high << 16;
    match name {
        "v_mov_b32" => a,
        "v_cvt_f32_i32" => (a as i32 as f32).to_bits(),
        "v_cvt_u32_f32" => x as u32,
        "v_cvt_i32_f32" => x as i32 as u32,
        "v_cvt_flr_i32_f32" if x.is_nan() => 0x7fff_ffff + (a >> 31),
        "v_cvt_flr_i32_f32" => f64::from(x).floor() as i32 as u32,
        "v_cvt_f32_u32" => (a as f32).to_bits(),
        "v_and_b32" => a & b,
        "v_or_b32" => a | b,
        "v_xor_b32" => a ^ b,
        "v_lshrrev_b32" => b >> (a & 31),
        "v_bfe_u32" => ((u64::from(a) >> (b & 31)) & ((1 << (c & 31)) - 1)) as u32,
        "v_bfi_b32" => (a & b) | (!a & c),
        "v_mul_lo_u32" => a.wrapping_mul(b),
        "v_mul_hi_u32" => ((u64::from(a) * u64::from(b)) >> 32) as u32,
        "v_and_or_b32" => (a & b) | c,
        "v_or3_b32" => a | b | c,
        "v_xor3_b32" => a ^ b ^ c,
        "v_add3_u32" => a.wrapping_add(b).wrapping_add(c),
        "v_lshl_or_b32" => (a << (b & 31)) | c,
        "v_add_lshl_u32" => a.wrapping_add(b) << (c & 31),
        "v_xad_u32" => (a ^ b).wrapping_add(c),
        "v_lshlrev_b32" => b << (a & 31),
        "v_ashrrev_i32" => (b as i32 >> (a & 31)) as u32,
        "v_add_nc_u32" => a.wrapping_add(b),
        "v_sub_nc_u32" => a.wrapping_sub(b),
        "v_subrev_nc_u32" => b.wrapping_sub(a),
        "v_mul_hi_i32" => ((i64::from(a as i32) * i64::from(b as i32)) >> 32) as u32,
        "v_lshl_add_u32" => (a << (b & 31)).wrapping_add(c),
        "v_sad_u32" => a.abs_diff(b).wrapping_add(c),
        "v_cvt_pkrtz_f16_f32" => pair(half_toward_zero(x), half_toward_zero(f32::from_bits(b))),
        "v_cvt_pknorm_i16_f32" => pair(normalized(x, true), normalized(f32::from_bits(b), true)),
        "v_cvt_pknorm_u16_f32" => pair(normalized(x, false), normalized(f32::from_bits(b), false)),
        "v_cvt_pk_u16_u32" => pair(a.min(0xffff), b.min(0xffff)),
        "v_cvt_pk_i16_i32" => {
            let held = |word: u32| (word as i32).clamp(-0x8000, 0x7fff) as u32;
            pair(held(a), held(b))
        }
        other => more::integer(other, [a, b, c]).unwrap_or_else(|| panic!("{other}")),
    }
}

impl Machine<'_> {
    pub(super) fn set_vector(&mut self, operand: &Operand, offset: usize, word: u32) {
        let Register::Vgpr(number) = operand.register else {
            panic!("{operand:?}");
        };
        if self.on() {
            self.vector[usize::from(number) + offset] = word;
        }
    }

    pub fn vector_operation(&mut self, instruction: &Instruction) {
        let name = instruction.mnemonic();
        if name.starts_with("image_") {
            return self.image(instruction);
        }
        if let Control::Packed { .. } = instruction.control {
            return self.packed(instruction);
        }
        if super::half::is_half(name) {
            return self.half(instruction);
        }
        let mut words = [0; 3];
        for (index, (word, source)) in words.iter_mut().zip(&instruction.sources).enumerate() {
            if source.dwords == 1 {
                *word = modified(source, selected(instruction, index, self.word(source)));
            }
        }
        let name = self.relative(instruction, name, &mut words);
        let flush = self.flush && reads_floats(name);
        if flush {
            words = words.map(flushed);
        }
        if let Some(outcome) = name.strip_prefix("v_cmpx_") {
            let holds = self.on() && compare(outcome, words[0], words[1]);
            return self.set_mask(EXEC, u64::from(holds));
        }
        let destination = instruction.destination.expect("a destination");
        if let Some(outcome) = name.strip_prefix("v_cmp_") {
            let holds = self.on() && compare(outcome, words[0], words[1]);
            return self.set_mask(Self::number(destination.register), u64::from(holds));
        }
        // Only lane 0, the one followed, can be on and has registers; with none on, it is read.
        if name == "v_readfirstlane_b32" || name == "v_readlane_b32" {
            let other = name == "v_readlane_b32" && words[1] & 63 != 0;
            assert!(!other, "{name} of a lane this interpreter lacks");
            self.scalar[Self::number(destination.register)] = words[0];
            return;
        }
        let old = match destination.register {
            Register::Vgpr(number) => self.vector[usize::from(number)],
            other => panic!("{other:?}"),
        };
        if let Some(carry) = &instruction.carry {
            let incoming = match instruction.sources.get(2) {
                Some(source) => self.mask(Self::number(source.register)) & 1,
                None => 0,
            };
            let (value, out) = more::carried(name, [words[0], words[1]], incoming)
                .unwrap_or_else(|| panic!("{name}"));
            self.set_vector(&destination, 0, placed(instruction, old, value));
            return self.set_mask(Self::number(carry.register), u64::from(self.on() && out));
        }
        if let Control::Interpolate { attribute, channel } = instruction.control {
            let [origin, along, across] = self.world.plane(attribute, channel);
            let weight = f32::from_bits(words[0]);
            // The source names P10, P20 or P0: the change along each weight, or the origin.
            let parameter = match instruction.sources[0].register {
                Register::Vgpr(parameter) => parameter,
                other => panic!("{other:?}"),
            };
            let value = match name {
                "v_interp_mov_f32" => [along, across, origin][usize::from(parameter)],
                "v_interp_p1_f32" => weight * along + origin,
                "v_interp_p2_f32" => weight * across + f32::from_bits(old),
                other => panic!("{other}"),
            };
            return self.set_vector(&destination, 0, value.to_bits());
        }
        if name == "v_cndmask_b32" {
            let picks_second = self.long(&instruction.sources[2]) & 1 != 0;
            let chosen = if picks_second { words[1] } else { words[0] };
            let value = placed(instruction, old, result(instruction, chosen));
            return self.set_vector(&destination, 0, value);
        }
        if ["v_mac_f32", "v_fmac_f32"].contains(&name) {
            words[2] = if flush { flushed(old) } else { old };
        }
        let floats = words.map(f32::from_bits);
        let float = float::unary(name, floats[0]).or_else(|| combine(name, floats, flush));
        let value = match float {
            Some(value) if flush => flushed(result(instruction, flushed(value.to_bits()))),
            Some(value) => result(instruction, value.to_bits()),
            None => result(instruction, integer(name, words)),
        };
        self.set_vector(&destination, 0, placed(instruction, old, value));
    }
}
