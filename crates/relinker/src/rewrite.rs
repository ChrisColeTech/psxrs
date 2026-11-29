use crate::layout::LaidOutModule;
use crate::{FallbackManifest, ModuleInput, PatchAction, PatchManifest, RelinkError, plan_patches};

pub fn apply(
    input: &ModuleInput,
    output: &mut LaidOutModule,
) -> Result<Vec<PatchManifest>, RelinkError> {
    let mut planned = Vec::new();
    for extent in &input.code_extents {
        let bytes = source_bytes(input, extent.address, extent.size)?;
        let records = plan_patches(extent.address, bytes).map_err(|error| {
            RelinkError::new(
                &input.path,
                extent.address + error.offset as u64,
                "code extent",
                error.to_string(),
            )
        })?;
        planned.extend(records);
    }
    let mut manifest = Vec::with_capacity(planned.len());
    for record in planned {
        let replacement = match record.action {
            PatchAction::ReplaceWithSameLengthNop => vec![0x90; record.original.len()],
            PatchAction::RuntimeTrapRequired
            | PatchAction::BlockCopyRequired
            | PatchAction::Unsupported => trap(record.original.len()),
            PatchAction::DirectJump => direct_jump(output, record.address, record.original.len())?,
        };
        replace(output, record.address, &replacement)?;
        manifest.push(PatchManifest {
            module: input.path.clone(),
            address: record.address + (output.base - output.original_base),
            size: replacement.len(),
            class: record.class.name().to_owned(),
            action: action_name(record.action).to_owned(),
            original: hex(&record.original),
            replacement: hex(&replacement),
        });
    }
    Ok(manifest)
}

pub fn fallbacks() -> Vec<FallbackManifest> {
    vec![
        FallbackManifest {
            class: "generated-code".to_owned(),
            reason: "code created after relinking is outside loader-proven extents".to_owned(),
            veh_class: "unknown-illegal-instruction".to_owned(),
        },
        FallbackManifest {
            class: "short-static-site".to_owned(),
            reason: "site cannot contain a five-byte branch without a proven enclosing block"
                .to_owned(),
            veh_class: "sse4a-or-amd-only".to_owned(),
        },
        FallbackManifest {
            class: "static-thunk".to_owned(),
            reason: "R2 must bind the emitted branch target to a native semantic thunk".to_owned(),
            veh_class: "unknown-illegal-instruction".to_owned(),
        },
    ]
}

fn direct_jump(
    output: &mut LaidOutModule,
    guest_address: u64,
    length: usize,
) -> Result<Vec<u8>, RelinkError> {
    let delta = output.base - output.original_base;
    let site = guest_address + delta;
    let segment = output
        .segments
        .iter_mut()
        .find(|segment| segment.flags & loader::constants::PF_X != 0)
        .ok_or_else(|| RelinkError::new(&output.path, site, "rewrite thunk", "no RX segment"))?;
    let thunk = segment.mapped_address + segment.bytes.len() as u64;
    segment.bytes.extend_from_slice(&[0xCC, 0xC3]);
    let displacement = i64::try_from(thunk)
        .ok()
        .and_then(|target| i64::try_from(site + 5).ok().map(|next| target - next))
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| {
            RelinkError::new(
                &output.path,
                site,
                "rewrite branch",
                "thunk outside rel32 range",
            )
        })?;
    let mut replacement = vec![0x90; length];
    replacement[0] = 0xE9;
    replacement[1..5].copy_from_slice(&displacement.to_le_bytes());
    Ok(replacement)
}

fn source_bytes(input: &ModuleInput, address: u64, size: usize) -> Result<&[u8], RelinkError> {
    let size = u64::try_from(size).map_err(|_| {
        RelinkError::new(&input.path, address, "code extent", "size does not fit u64")
    })?;
    loader::formats::address::virtual_bytes(
        &input.image,
        &input.bytes,
        address,
        size,
        "code extent",
    )
    .map_err(RelinkError::from)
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
        if let Some(target) = segment
            .bytes
            .get_mut(offset as usize..offset as usize + replacement.len())
        {
            target.copy_from_slice(replacement);
            return Ok(());
        }
    }
    Err(RelinkError::new(
        &output.path,
        address,
        "rewrite site",
        "outside mapped PT_LOAD ranges",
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

fn action_name(action: PatchAction) -> &'static str {
    match action {
        PatchAction::DirectJump => "runtime-fallback-thunk",
        PatchAction::BlockCopyRequired => "runtime-fallback-short-site",
        PatchAction::ReplaceWithSameLengthNop => "same-length-nop",
        PatchAction::RuntimeTrapRequired => "runtime-fallback-trap",
        PatchAction::Unsupported => "unsupported",
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
