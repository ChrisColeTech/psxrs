//! The little-endian fields of libSceVideodec's structs, and the sizes `QueryResourceInfo`
//! derives from a configuration. reference-matched: shadPS4 `libraries/videodec/videodec.cpp:15-49`.

use crate::{Args, RegistryError};

/// An integer argument, zero when missing.
pub(crate) fn int(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

pub(crate) fn u64_at(args: &dyn Args, base: u64, offset: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0u8; 8];
    args.read_memory(base + offset, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(crate) fn u32_at(args: &dyn Args, base: u64, offset: u64) -> Result<u32, RegistryError> {
    let mut bytes = [0u8; 4];
    args.read_memory(base + offset, &mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

pub(crate) fn i32_at(args: &dyn Args, base: u64, offset: u64) -> Result<i32, RegistryError> {
    Ok(u32_at(args, base, offset)? as i32)
}

pub(crate) fn put_u64(
    args: &dyn Args,
    base: u64,
    offset: u64,
    value: u64,
) -> Result<(), RegistryError> {
    args.write_memory(base + offset, &value.to_le_bytes())
}

pub(crate) fn put_u32(
    args: &dyn Args,
    base: u64,
    offset: u64,
    value: u32,
) -> Result<(), RegistryError> {
    args.write_memory(base + offset, &value.to_le_bytes())
}

pub(crate) fn put_u8(args: &dyn Args, address: u64, value: u8) -> Result<(), RegistryError> {
    args.write_memory(address, &[value])
}

/// The config's worst-case dimensions and DPB count: its own maximums when set, else 1920x1080
/// (3840x2160 from level 150) and eight.
pub(crate) fn worst_case(args: &dyn Args, config: u64) -> Result<(i32, i32, i32), RegistryError> {
    let (width, height) = (i32_at(args, config, 20)?, i32_at(args, config, 24)?);
    let dpb = i32_at(args, config, 28)?;
    let (width, height) = if width > 0 && height > 0 {
        (width, height)
    } else if u32_at(args, config, 16)? >= 150 {
        (3840, 2160)
    } else {
        (1920, 1080)
    };
    Ok((width, height, if dpb > 0 { dpb } else { 8 }))
}

/// `align(width, 256) * align(height, 16) * 3 / 2`, or 0 for a degenerate size.
pub(crate) fn frame_size_bytes(width: i32, height: i32) -> u64 {
    if width <= 0 || height <= 0 {
        return 0;
    }
    let padded = align(width as u64, 256) * align(height as u64, 16);
    padded * 3 / 2
}

pub(crate) fn align(value: u64, unit: u64) -> u64 {
    value.div_ceil(unit) * unit
}
