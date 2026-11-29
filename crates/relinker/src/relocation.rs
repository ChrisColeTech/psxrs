use crate::layout::LaidOutModule;
use crate::{ModuleInput, RelinkError};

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

pub fn apply(input: &ModuleInput, output: &mut LaidOutModule) -> Result<usize, RelinkError> {
    let delta = output.base - output.original_base;
    let base = output.base;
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
        let (place, bytes) = target(output, relocation.offset, width)?;
        let implicit = read(bytes);
        let addend = relocation.addend.unwrap_or(implicit as i64) as i128;
        let symbol = if relocation.kind == R_X86_64_DTPMOD64 {
            1
        } else if relocation.kind == R_X86_64_RELATIVE {
            base as i128
        } else if matches!(relocation.kind, R_X86_64_DTPOFF64 | R_X86_64_TPOFF64) {
            resolve_symbol(input, relocation.symbol, 0)? as i128
        } else {
            resolve_symbol(input, relocation.symbol, delta)? as i128
        };
        let value = if relocation.kind == R_X86_64_PC32 {
            symbol + addend - place as i128
        } else {
            symbol + addend
        };
        write(input, relocation.offset, relocation.kind, bytes, value)?;
    }
    Ok(input.image.dynamic.relocations.len())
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
        if let Some(bytes) = segment
            .bytes
            .get_mut(offset as usize..offset as usize + width)
        {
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

fn resolve_symbol(input: &ModuleInput, index: u32, delta: u64) -> Result<u64, RelinkError> {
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
        return Ok(0);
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

fn read(bytes: &[u8]) -> u64 {
    let mut value = [0u8; 8];
    value[..bytes.len()].copy_from_slice(bytes);
    u64::from_le_bytes(value)
}

fn write(
    input: &ModuleInput,
    offset: u64,
    kind: u32,
    bytes: &mut [u8],
    value: i128,
) -> Result<(), RelinkError> {
    let valid = match kind {
        R_X86_64_PC32 | R_X86_64_32S => i32::try_from(value).is_ok(),
        R_X86_64_32 => u32::try_from(value).is_ok(),
        _ => u64::try_from(value).is_ok(),
    };
    if !valid {
        return Err(RelinkError::new(
            &input.path,
            offset,
            "relocation value",
            "does not fit destination field",
        ));
    }
    bytes.copy_from_slice(&(value as u64).to_le_bytes()[..bytes.len()]);
    Ok(())
}
