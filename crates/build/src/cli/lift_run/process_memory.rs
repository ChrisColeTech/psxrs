//! The process's memory sizes. A source whose metadata gives a budget (`package`'s
//! `memory_budget`: a `param.json` source) uses it; otherwise they come from the
//! `PT_SCE_PROC_PARAM` parameters, read from the lifted package's module images: the flexible
//! size (448 MiB unless the parameters name one) and the direct memory left beside it.

use std::path::Path;

use crate::lift::Manifest;

#[derive(Clone, Copy, Debug)]
pub(super) struct MemorySizes {
    pub direct: u64,
    pub flexible: u64,
    /// Direct memory may have any memory type: the rule of the console whose budget
    /// `param.json` gives (the PS5).
    pub any_direct_type: bool,
}

pub(super) fn sizes(root: &Path, manifest: &Manifest) -> Result<MemorySizes, String> {
    if !manifest.source.is_empty() {
        let budget = package::services::memory_budget(Path::new(&manifest.source))
            .map_err(|error| error.to_string())?;
        if let Some(budget) = budget {
            return Ok(MemorySizes {
                direct: budget.direct,
                flexible: budget.flexible,
                any_direct_type: true,
            });
        }
    }
    let address = manifest
        .runtime
        .process_parameters
        .ok_or_else(|| "process parameters are not present".to_owned())?;
    let segments = read_segments(root, manifest)?;
    let read = |address| read_u64(&segments, address);
    let size = read(address)?;
    let sdk = if size >= 0x18 {
        read(address + 0x10)?
    } else {
        0
    };
    let memory = if size >= 0x48 {
        read(address + 0x40)?
    } else {
        0
    };
    let memory_size = if memory != 0 { read(memory)? } else { 0 };
    let flexible_pointer = if memory_size >= 0x18 {
        read(memory + 0x10)?
    } else {
        0
    };
    let flexible = if flexible_pointer != 0 {
        read(flexible_pointer)?
    } else {
        448 << 20
    };
    let extended = if memory != 0 && memory_size >= 0x30 {
        let pointer = read(memory + 0x28)?;
        pointer != 0 && read_byte(&segments, pointer)? != 0
    } else {
        false
    };
    let mut total = 5_248u64;
    if (sdk as u32) < 0x0500_0000 && !extended {
        total -= 128;
    }
    Ok(MemorySizes {
        direct: total.saturating_sub((flexible >> 20) + 64) << 20,
        flexible,
        any_direct_type: false,
    })
}

fn read_segments(root: &Path, manifest: &Manifest) -> Result<Vec<(u64, Vec<u8>)>, String> {
    let mut segments = Vec::new();
    for module in &manifest.runtime_modules {
        let bytes = std::fs::read(root.join(&module.output)).map_err(|error| error.to_string())?;
        let count = read_u32_at(&bytes, 24)? as usize;
        let mut offset = 28usize;
        for _ in 0..count {
            let address = read_u64_at(&bytes, offset)?;
            let size = read_u64_at(&bytes, offset + 8)? as usize;
            let ranges = read_u32_at(&bytes, offset + 28)? as usize;
            offset += 32;
            let end = offset
                .checked_add(size)
                .ok_or_else(|| "module size overflow".to_owned())?;
            let data = bytes
                .get(offset..end)
                .ok_or_else(|| "truncated module segment".to_owned())?;
            segments.push((address, data.to_vec()));
            offset = end
                .checked_add(
                    ranges
                        .checked_mul(16)
                        .ok_or_else(|| "module authored-range count overflow".to_owned())?,
                )
                .ok_or_else(|| "module authored-range size overflow".to_owned())?;
            if offset > bytes.len() {
                return Err("truncated module authored ranges".to_owned());
            }
        }
    }
    Ok(segments)
}

fn read_u64(segments: &[(u64, Vec<u8>)], address: u64) -> Result<u64, String> {
    let mut bytes = [0; 8];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = read_byte(segments, address + index as u64)?;
    }
    Ok(u64::from_le_bytes(bytes))
}

fn read_byte(segments: &[(u64, Vec<u8>)], address: u64) -> Result<u8, String> {
    segments
        .iter()
        .rev()
        .find_map(|(start, bytes)| bytes.get(address.checked_sub(*start)? as usize).copied())
        .ok_or_else(|| format!("process parameter address {address:#x} is not mapped"))
}

fn read_u64_at(bytes: &[u8], offset: usize) -> Result<u64, String> {
    let value = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| "truncated u64".to_owned())?;
    let mut output = [0; 8];
    output.copy_from_slice(value);
    Ok(u64::from_le_bytes(output))
}

fn read_u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| "truncated u32".to_owned())?;
    let mut output = [0; 4];
    output.copy_from_slice(value);
    Ok(u32::from_le_bytes(output))
}
