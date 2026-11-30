use crate::layout::LaidOutModule;
use crate::{ModuleInput, RelinkError};
use std::collections::BTreeMap;

const R_X86_64_64: u32 = 1;
const R_X86_64_PC32: u32 = 2;
const R_X86_64_GLOB_DAT: u32 = 6;
const R_X86_64_JUMP_SLOT: u32 = 7;
const R_X86_64_RELATIVE: u32 = 8;
const R_X86_64_32: u32 = 10;
const R_X86_64_32S: u32 = 11;
const R_X86_64_DTPMOD64: u32 = 16;
const R_X86_64_DTPOFF64: u32 = 17;
const R_X86_64_TPOFF64: u32 = 18;

pub fn apply(
    input: &ModuleInput,
    output: &mut LaidOutModule,
    plain_exports: &BTreeMap<String, u64>,
) -> Result<usize, RelinkError> {
    let delta = output.base - output.original_base;
    for relocation in &input.image.dynamic.relocations {
        let width = match relocation.kind {
            R_X86_64_PC32 | R_X86_64_32 | R_X86_64_32S => 4,
            R_X86_64_64 | R_X86_64_GLOB_DAT | R_X86_64_JUMP_SLOT | R_X86_64_RELATIVE => 8,
            R_X86_64_DTPMOD64 | R_X86_64_DTPOFF64 | R_X86_64_TPOFF64 => 8,
            other => {
                return Err(RelinkError::new(
                    &input.path,
                    relocation.offset,
                    "relocation kind",
                    format!("unsupported x86-64 relocation {other}"),
                ));
            }
        };
        let (place, implicit) = read_target(output, relocation.offset, width)?;
        let addend = relocation.addend.unwrap_or(implicit as i64) as i128;
        let symbol = if relocation.kind == R_X86_64_DTPMOD64 {
            output
                .tls
                .as_ref()
                .map(|tls| tls.module_id as i128)
                .ok_or_else(|| tls_error(input, relocation.offset))?
        } else if relocation.kind == R_X86_64_RELATIVE {
            delta as i128
        } else if relocation.kind == R_X86_64_DTPOFF64 {
            tls_symbol_offset(input, output, relocation.symbol)?
        } else if relocation.kind == R_X86_64_TPOFF64 {
            output
                .tls
                .as_ref()
                .ok_or_else(|| tls_error(input, relocation.offset))?
                .offset_from_tcb as i128
                + tls_symbol_offset(input, output, relocation.symbol)?
        } else {
            resolve_symbol(input, relocation.symbol, delta, plain_exports)? as i128
        };
        let value = if relocation.kind == R_X86_64_PC32 {
            symbol + addend - place as i128
        } else {
            symbol + addend
        };
        let (_, bytes) = target(output, relocation.offset, width)?;
        crate::relocation_value::write(input, relocation.offset, relocation.kind, bytes, value)?;
    }
    Ok(input.image.dynamic.relocations.len())
}
fn read_target(
    output: &LaidOutModule,
    address: u64,
    width: usize,
) -> Result<(u64, u64), RelinkError> {
    for segment in &output.segments {
        let Some(offset) = address.checked_sub(segment.guest_address) else {
            continue;
        };
        if let Some(bytes) = segment.bytes.get(offset as usize..offset as usize + width) {
            return Ok((
                segment.mapped_address + offset,
                crate::relocation_value::read(bytes),
            ));
        }
    }
    Err(RelinkError::new(
        &output.path,
        address,
        "relocation target",
        "outside mapped PT_LOAD ranges",
    ))
}

fn tls_symbol_offset(
    input: &ModuleInput,
    output: &LaidOutModule,
    index: u32,
) -> Result<i128, RelinkError> {
    let tls = output
        .tls
        .as_ref()
        .ok_or_else(|| tls_error(input, index as u64))?;
    let symbol = resolve_symbol(input, index, 0, &BTreeMap::new())?;
    symbol
        .checked_sub(tls.image - (output.base - output.original_base))
        .map(i128::from)
        .ok_or_else(|| tls_error(input, symbol))
}

fn tls_error(input: &ModuleInput, offset: u64) -> RelinkError {
    RelinkError::new(
        &input.path,
        offset,
        "TLS relocation",
        "missing or invalid PT_TLS",
    )
}

fn target(
    output: &mut LaidOutModule,
    address: u64,
    width: usize,
) -> Result<(u64, &mut [u8]), RelinkError> {
    for segment in &mut output.segments {
        let Some(offset) = address.checked_sub(segment.guest_address) else {
            continue;
        };
        let start = offset as usize;
        let end = start + width;
        if end <= segment.bytes.len() {
            segment.patch_ranges.push((start, end));
            let bytes = &mut segment.bytes[start..end];
            return Ok((segment.mapped_address + offset, bytes));
        }
    }
    Err(RelinkError::new(
        &output.path,
        address,
        "relocation target",
        "outside mapped PT_LOAD ranges",
    ))
}

fn resolve_symbol(
    input: &ModuleInput,
    index: u32,
    delta: u64,
    plain_exports: &BTreeMap<String, u64>,
) -> Result<u64, RelinkError> {
    let symbol = input
        .image
        .dynamic
        .symbols
        .get(index as usize)
        .ok_or_else(|| {
            RelinkError::new(
                &input.path,
                index as u64,
                "relocation symbol",
                "index out of range",
            )
        })?;
    if symbol.section == loader::constants::SHN_UNDEF {
        if symbol.name.contains('#') || symbol.binding == 2 {
            return Ok(0);
        }
        return plain_exports.get(&symbol.name).copied().ok_or_else(|| {
            RelinkError::new(
                &input.path,
                index as u64,
                "relocation symbol",
                format!("unresolved plain symbol {}", symbol.name),
            )
        });
    }
    symbol.value.checked_add(delta).ok_or_else(|| {
        RelinkError::new(
            &input.path,
            symbol.value,
            "relocation symbol",
            "address overflow",
        )
    })
}
