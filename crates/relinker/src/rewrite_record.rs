use crate::{ModuleInput, PatchAction, PatchRecord, RelinkError, plan_patches};

pub fn collect(input: &ModuleInput) -> Result<Vec<PatchRecord>, RelinkError> {
    let mut records = Vec::new();
    for extent in &input.code_extents {
        let bytes = loader::formats::address::virtual_bytes(
            &input.image,
            &input.bytes,
            extent.address,
            extent.size as u64,
            "code extent",
        )?;
        records.extend(plan_patches(extent.address, bytes).map_err(|error| {
            RelinkError::new(
                &input.path,
                extent.address,
                "code extent",
                error.to_string(),
            )
        })?);
    }
    records.sort_by_key(|record| record.address);
    Ok(records)
}

pub fn same_length(record: &PatchRecord) -> bool {
    record.action == PatchAction::ReplaceWithSameLengthNop
        || matches!(
            record.instruction.as_str(),
            "monitorx" | "mwaitx" | "stosb" | "stosd" | "stosq"
        )
}

pub fn same_length_bytes(record: &PatchRecord) -> Vec<u8> {
    match record.instruction.as_str() {
        "mwaitx" => vec![0xF3, 0x90, 0x90],
        "stosb" | "stosd" | "stosq" => record.original.clone(),
        _ => vec![0x90; record.original.len()],
    }
}
