//! Exact WordPath traversal shared by planned and fallback descriptor reads.
use super::{read, within_limit};
use crate::model::Error;
use crate::services::measured::{self, Kind};
use os::GuestAccess;
use shader::WordPath;

const POINTER_MASK: u64 = 0xffff_ffff_ffff;

pub(super) fn pointer(words: &[u32]) -> u64 {
    match words {
        [low, high, ..] => (u64::from(*low) | u64::from(*high) << 32) & POINTER_MASK,
        _ => 0,
    }
}

pub(in crate::services::renderer) fn words_at(
    path: &WordPath,
    user: &[u32],
    memory: &dyn GuestAccess,
    count: usize,
) -> Result<Vec<u32>, Error> {
    let Some(address) = terminal(path, user, memory, count)? else {
        return Ok(user[path.register as usize..path.register as usize + count].to_vec());
    };
    let length = count as u64 * 4; // terminal checked this multiplication and limit.
    let bytes = measured::read(Kind::Descriptors, address, length, || {
        read(memory, address, length)
    })?;
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect())
}

pub(in crate::services::renderer) fn terminal(
    path: &WordPath,
    user: &[u32],
    memory: &dyn GuestAccess,
    count: usize,
) -> Result<Option<u64>, Error> {
    let start = path.register as usize;
    let missing = || Error::Request(format!("{path} is outside the stage's user data"));
    let Some((last, parents)) = path.hops.split_last() else {
        let end = start.checked_add(count).ok_or_else(missing)?;
        user.get(start..end).ok_or_else(missing)?;
        return Ok(None);
    };
    let mut address = pointer(user.get(start..start + 2).ok_or_else(missing)?);
    for hop in parents {
        let at = address + u64::from(*hop) * 4; // 48-bit pointer plus a 32-bit word offset fits.
        let mut bytes = [0u8; 8];
        measured::read(Kind::Descriptors, at, 8, || memory.read(at, &mut bytes))
            .map_err(|error| Error::Guest(error.to_string()))?;
        address = u64::from_le_bytes(bytes) & POINTER_MASK;
    }
    let at = address + u64::from(*last) * 4;
    let bytes = (count as u64).checked_mul(4).ok_or_else(missing)?;
    within_limit(at, bytes)?;
    Ok(Some(at))
}
