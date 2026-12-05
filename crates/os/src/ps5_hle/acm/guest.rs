//! Reads and writes of the title's memory in the shapes libSceAcm's structures use.

use crate::Args;

pub(super) fn bytes(args: &dyn Args, address: u64, count: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0; count];
    args.read_memory(address, &mut bytes).ok()?;
    Some(bytes)
}

pub(super) fn u32_at(args: &dyn Args, address: u64) -> Option<u32> {
    let mut bytes = [0; 4];
    args.read_memory(address, &mut bytes).ok()?;
    Some(u32::from_le_bytes(bytes))
}

pub(super) fn u64_at(args: &dyn Args, address: u64) -> Option<u64> {
    let mut bytes = [0; 8];
    args.read_memory(address, &mut bytes).ok()?;
    Some(u64::from_le_bytes(bytes))
}

/// The `index`th pointer of the array at `list`.
pub(super) fn pointer(args: &dyn Args, list: u64, index: u64) -> Option<u64> {
    u64_at(args, list.checked_add(index.checked_mul(8)?)?)
}

pub(super) fn floats(args: &dyn Args, address: u64, count: usize) -> Option<Vec<f32>> {
    let raw = bytes(args, address, count * 4)?;
    let words = raw.as_chunks::<4>().0.iter();
    Some(words.map(|word| f32::from_le_bytes(*word)).collect())
}

pub(super) fn write_floats(args: &dyn Args, address: u64, values: &[f32]) -> bool {
    let raw: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    args.write_memory(address, &raw).is_ok()
}

/// The batch info block: `{buffer, offset, size}`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Info {
    pub buffer: u64,
    pub offset: u64,
    pub size: u64,
}

pub(super) fn info(args: &dyn Args, address: u64) -> Option<Info> {
    Some(Info {
        buffer: u64_at(args, address)?,
        offset: u64_at(args, address + 8)?,
        size: u64_at(args, address + 16)?,
    })
}

pub(super) fn write_info(args: &dyn Args, address: u64, info: Info) -> bool {
    let words = [info.buffer, info.offset, info.size];
    let raw: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    args.write_memory(address, &raw).is_ok()
}
