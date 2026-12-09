//! `IT_RELEASE_MEM`: the fence value it writes, or the GDS words it copies, and the range the
//! latter reads so the shadow `gds` can be refreshed from the device's one buffer.

use std::time::{SystemTime, UNIX_EPOCH};

use os::GuestAccess;

use super::{store, words};
use crate::constants::opcodes::GPU_CORE_CLOCK_HZ;

/// The GDS range an `IT_RELEASE_MEM` packet copies into memory (select 5), so the shadow `gds`
/// can be refreshed from the device's one buffer before the copy. `None` for every other
/// select, which reads no GDS.
pub(crate) fn release_gds_range(body: &[u32]) -> Result<Option<std::ops::Range<usize>>, String> {
    let [_, control, _, _, data_low, _] = words(body)?;
    if control >> 29 & 7 != 5 {
        return Ok(None);
    }
    let offset = (data_low & 0xffff) as usize;
    let dwords = (data_low >> 16 & 0xffff) as usize;
    let range = offset
        .checked_add(dwords * 4)
        .filter(|end| *end <= crate::constants::GDS_BYTES as usize)
        .map(|end| Some(offset..end))
        .ok_or_else(|| format!("a release of {dwords} GDS words at {offset:#x} leaves it"))?;
    if super::super::transfers::diag() {
        eprintln!("lift gds release {range:?}");
    }
    Ok(range)
}

/// `IT_RELEASE_MEM`: writes the fence value the packet selects (or copies GDS words into
/// memory); true when it also raises an interrupt.
/// reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:910-995` (the selects),
/// `liverpool.cpp:1222-1233`.
pub(crate) fn release_mem(
    body: &[u32],
    gds: &[u8],
    memory: &dyn GuestAccess,
) -> Result<bool, String> {
    let [_, control, low, high, data_low, data_high] = words(body)?;
    let address = u64::from(low) | u64::from(high) << 32;
    let select = control >> 29 & 7;
    match select {
        0 => {}
        1 => store(memory, address, &data_low.to_le_bytes())?,
        2 => {
            let data = u64::from(data_low) | u64::from(data_high) << 32;
            store(memory, address, &data.to_le_bytes())?;
        }
        3 | 4 => {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let nanoseconds = now.map_err(|error| error.to_string())?.as_nanos();
            let clock = match select {
                3 => nanoseconds,
                _ => nanoseconds * GPU_CORE_CLOCK_HZ / 1_000_000_000,
            } as u64;
            store(memory, address, &clock.to_le_bytes())?;
        }
        5 => {
            // `data_lo` is the GDS byte offset and dword count; the words go to memory.
            let offset = (data_low & 0xffff) as usize;
            let dwords = (data_low >> 16 & 0xffff) as usize;
            let end = offset
                .checked_add(dwords * 4)
                .filter(|end| *end <= gds.len())
                .ok_or_else(|| {
                    format!("a release of {dwords} GDS words at {offset:#x} leaves it")
                })?;
            store(memory, address, &gds[offset..end])?;
        }
        other => return Err(format!("a release with data select {other}")),
    }
    match control >> 24 & 7 {
        0 | 3 => Ok(false),
        1 | 2 => Ok(true),
        other => Err(format!("a release with interrupt select {other}")),
    }
}
