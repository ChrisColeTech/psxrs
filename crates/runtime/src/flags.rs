pub const FLAG_CF: u64 = 1 << 0;
pub const FLAG_PF: u64 = 1 << 2;
pub const FLAG_AF: u64 = 1 << 4;
pub const FLAG_ZF: u64 = 1 << 6;
pub const FLAG_SF: u64 = 1 << 7;
pub const FLAG_OF: u64 = 1 << 11;
pub const ARITHMETIC_FLAGS: u64 = FLAG_CF | FLAG_PF | FLAG_AF | FLAG_ZF | FLAG_SF | FLAG_OF;

pub fn parity(value: u64) -> bool {
    (value as u8).count_ones().is_multiple_of(2)
}

pub fn width_mask(width: u32) -> u64 {
    match width {
        8 => u8::MAX.into(),
        16 => u16::MAX.into(),
        32 => u32::MAX.into(),
        _ => u64::MAX,
    }
}

pub fn add_flags(left: u64, right: u64, result: u64, width: u32) -> u64 {
    let mask = width_mask(width);
    let sign = 1u64 << (width - 1);
    let left = left & mask;
    let right = right & mask;
    let result = result & mask;
    let carry = (left as u128 + right as u128) > mask as u128;
    pack_common(result, width)
        | ((carry as u64) * FLAG_CF)
        | ((((left ^ result) & (right ^ result) & sign != 0) as u64) * FLAG_OF)
        | ((((left ^ right ^ result) & 0x10 != 0) as u64) * FLAG_AF)
}

pub fn sub_flags(left: u64, right: u64, result: u64, width: u32) -> u64 {
    let mask = width_mask(width);
    let sign = 1u64 << (width - 1);
    let left = left & mask;
    let right = right & mask;
    let result = result & mask;
    pack_common(result, width)
        | (((left < right) as u64) * FLAG_CF)
        | ((((left ^ right) & (left ^ result) & sign != 0) as u64) * FLAG_OF)
        | ((((left ^ right ^ result) & 0x10 != 0) as u64) * FLAG_AF)
}

fn pack_common(result: u64, width: u32) -> u64 {
    let masked = result & width_mask(width);
    (((masked == 0) as u64) * FLAG_ZF)
        | ((((masked >> (width - 1)) & 1) != 0) as u64 * FLAG_SF)
        | ((parity(masked) as u64) * FLAG_PF)
}
