use std::collections::{BTreeMap, BTreeSet};

use iced_x86::Instruction;

use crate::layout::LaidOutModule;
use crate::{
    FallbackManifest, ModuleInput, PatchClass, PatchManifest, PatchRecord, RelinkError, block,
    lower, rewrite_record,
};

pub fn apply(
    input: &ModuleInput,
    output: &mut LaidOutModule,
) -> Result<Vec<PatchManifest>, RelinkError> {
    let instructions = block::decode(input)?;
    let targets = block::targets(input, &instructions);
    let records = rewrite_record::collect(input)?;
    let by_address: BTreeMap<u64, PatchRecord> = records
        .iter()
        .cloned()
        .map(|record| (record.address, record))
        .collect();
    let tls_slot = if records
        .iter()
        .any(|record| record.class == PatchClass::FsMemory && !rewrite_record::same_length(record))
    {
        let address = append(output, &[0; 8])?;
        output.tls_slot = Some(address);
        address
    } else {
        0
    };
    let mut consumed = BTreeSet::new();
    let mut manifest = Vec::with_capacity(records.len());
    for record in records {
        if consumed.contains(&record.address) {
            continue;
        }
        if rewrite_record::same_length(&record) {
            let replacement = rewrite_record::same_length_bytes(&record);
            replace(output, record.address, &replacement)?;
            manifest.push(entry(input, output, &record, &replacement, "static-inline"));
            continue;
        }
        if record.class == PatchClass::RawSystem {
            let replacement = trap(record.original.len());
            replace(output, record.address, &replacement)?;
            manifest.push(entry(
                input,
                output,
                &record,
                &replacement,
                "runtime-dispatch",
            ));
            continue;
        }
        let window = block::window(&input.path, record.address, &instructions, &targets)?;
        let thunk_ip = executable_end(output)?;
        let mut body = Vec::new();
        for instruction in &window {
            if let Some(site) = by_address.get(&instruction.ip()) {
                let at = thunk_ip + body.len() as u64;
                body.extend(lower::emit(
                    site.class,
                    instruction,
                    &input.path,
                    at,
                    tls_slot,
                )?);
                consumed.insert(site.address);
            } else {
                let at = thunk_ip + body.len() as u64;
                body.extend(block::relocate(*instruction, at, &input.path)?);
            }
        }
        let return_ip = window.last().map_or(record.address, Instruction::next_ip);
        body.extend_from_slice(&block::near_jump(
            thunk_ip + body.len() as u64,
            mapped(output, return_ip),
            &input.path,
        )?);
        append(output, &body)?;
        let window_size: usize = window.iter().map(Instruction::len).sum();
        let jump = block::near_jump(mapped(output, window[0].ip()), thunk_ip, &input.path)?;
        let mut replacement = vec![0x90; window_size];
        replacement[..jump.len()].copy_from_slice(&jump);
        replace(output, window[0].ip(), &replacement)?;
        for instruction in &window {
            if let Some(site) = by_address.get(&instruction.ip()) {
                manifest.push(entry(
                    input,
                    output,
                    site,
                    &replacement,
                    if window_size == site.original.len() {
                        "static-thunk"
                    } else {
                        "static-block-copy"
                    },
                ));
            }
        }
    }
    manifest.sort_by_key(|patch| patch.address);
    Ok(manifest)
}

pub fn fallbacks() -> Vec<FallbackManifest> {
    vec![FallbackManifest {
        class: "generated-code".to_owned(),
        reason: "code created after relinking is outside loader-proven extents".to_owned(),
        veh_class: "unknown-illegal-instruction".to_owned(),
    }]
}

fn executable_end(output: &LaidOutModule) -> Result<u64, RelinkError> {
    output
        .segments
        .iter()
        .find(|segment| segment.flags & loader::constants::PF_X != 0)
        .map(|segment| segment.mapped_address + segment.bytes.len() as u64)
        .ok_or_else(|| RelinkError::new(&output.path, 0, "rewrite thunk", "no RX segment"))
}

fn append(output: &mut LaidOutModule, bytes: &[u8]) -> Result<u64, RelinkError> {
    let segment = output
        .segments
        .iter_mut()
        .find(|segment| segment.flags & loader::constants::PF_X != 0)
        .ok_or_else(|| RelinkError::new(&output.path, 0, "rewrite thunk", "no RX segment"))?;
    let address = segment.mapped_address + segment.bytes.len() as u64;
    let start = segment.bytes.len();
    segment.bytes.extend_from_slice(bytes);
    segment.patch_ranges.push((start, segment.bytes.len()));
    Ok(address)
}

fn mapped(output: &LaidOutModule, guest: u64) -> u64 {
    guest + (output.base - output.original_base)
}

fn replace(
    output: &mut LaidOutModule,
    address: u64,
    replacement: &[u8],
) -> Result<(), RelinkError> {
    for segment in &mut output.segments {
        let Some(offset) = address.checked_sub(segment.guest_address) else {
            continue;
        };
        let start = offset as usize;
        let end = start + replacement.len();
        if end <= segment.bytes.len() {
            segment.patch_ranges.push((start, end));
            let target = &mut segment.bytes[start..end];
            target.copy_from_slice(replacement);
            return Ok(());
        }
    }
    Err(RelinkError::new(
        &output.path,
        address,
        "rewrite site",
        "outside PT_LOAD",
    ))
}

fn trap(length: usize) -> Vec<u8> {
    let mut bytes = vec![0x90; length];
    if length == 1 {
        bytes[0] = 0xCC;
    } else {
        bytes[..2].copy_from_slice(&[0x0F, 0x0B]);
    }
    bytes
}

fn entry(
    input: &ModuleInput,
    output: &LaidOutModule,
    record: &PatchRecord,
    replacement: &[u8],
    action: &str,
) -> PatchManifest {
    PatchManifest {
        module: input.path.clone(),
        address: mapped(output, record.address),
        size: record.original.len(),
        class: record.class.name().to_owned(),
        action: action.to_owned(),
        original: hex(&record.original),
        replacement: hex(replacement),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
