use crate::layout::LaidOutModule;
use crate::{BoundaryManifest, ModuleManifest, RelinkError, RelinkInput};

pub(crate) struct StartupFacts {
    pub initializers: Vec<u64>,
    pub finalizers: Vec<u64>,
    pub process_parameters: Option<u64>,
    pub boundary: Option<BoundaryManifest>,
}

pub(crate) fn collect(
    input: &RelinkInput,
    outputs: &[LaidOutModule],
    modules: &[ModuleManifest],
) -> Result<StartupFacts, RelinkError> {
    // libc first, then by path: the order the runtime calls initializers in. Finalizers are
    // each module's own DT_FINI in that same order; the runtime calls them in reverse.
    // A late module starts when the title loads it.
    let mut started: Vec<_> = modules
        .iter()
        .filter(|module| !module.main && module.late.is_none())
        .collect();
    started.sort_by_key(|module| (!module.path.ends_with("/libc.prx"), module.path.clone()));
    let initializers = started
        .iter()
        .filter_map(|module| module.initializer)
        .collect();
    let finalizers = started
        .iter()
        .filter_map(|module| module.finalizer)
        .collect();
    let process_parameters = input
        .modules
        .iter()
        .zip(outputs)
        .find(|(source, _)| source.main)
        .and_then(|(source, output)| {
            source
                .image
                .segments
                .iter()
                .find(|segment| segment.kind == loader::constants::PT_SCE_PROC_PARAM)
                .map(|segment| segment.address + output.base - output.original_base)
        });
    Ok(StartupFacts {
        initializers,
        finalizers,
        process_parameters,
        boundary: find_main_boundary(input, outputs)?,
    })
}

fn find_main_boundary(
    input: &RelinkInput,
    outputs: &[LaidOutModule],
) -> Result<Option<BoundaryManifest>, RelinkError> {
    let Some((source, output)) = input
        .modules
        .iter()
        .zip(outputs)
        .find(|(module, _)| module.main)
    else {
        return Ok(None);
    };
    let Some(initializer) = dynamic_address(source, output, loader::constants::DT_INIT) else {
        return Ok(None);
    };
    let segment = source
        .image
        .segments
        .iter()
        .find(|segment| {
            segment.kind == loader::constants::PT_LOAD
                && source.image.entry >= segment.address
                && source.image.entry < segment.address + segment.file_size
        })
        .ok_or_else(|| RelinkError::new(&source.path, source.image.entry, "entry", "not mapped"))?;
    let offset = usize::try_from(segment.offset + source.image.entry - segment.address)
        .map_err(|_| RelinkError::new(&source.path, source.image.entry, "entry", "overflow"))?;
    let bytes = source
        .bytes
        .get(offset..offset.saturating_add(0x100))
        .ok_or_else(|| RelinkError::new(&source.path, source.image.entry, "entry", "truncated"))?;
    if !bytes.starts_with(&[0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56, 0x53, 0x50]) {
        return Ok(None);
    }
    let mut decoder = iced_x86::Decoder::with_ip(
        64,
        bytes,
        source.image.entry + output.base - output.original_base,
        iced_x86::DecoderOptions::NONE,
    );
    let mut after_initializer = false;
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.mnemonic() != iced_x86::Mnemonic::Call
            || instruction.op0_kind() != iced_x86::OpKind::NearBranch64
        {
            continue;
        }
        let target = instruction.near_branch_target();
        if after_initializer {
            return Ok(Some(BoundaryManifest {
                name: "main-after-runtime-init".to_owned(),
                address: target,
                callsite: instruction.ip(),
            }));
        }
        after_initializer = target == initializer;
    }
    Ok(None)
}

pub(crate) fn align_tls(value: u64, alignment: u64) -> Result<u64, RelinkError> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(RelinkError::new(
            "TLS",
            value,
            "alignment",
            alignment.to_string(),
        ));
    }
    value
        .checked_add(alignment - 1)
        .map(|last| last & !(alignment - 1))
        .ok_or_else(|| RelinkError::new("TLS", value, "layout", "overflow"))
}

/// The module's unwind header and records, relocated to where the module is mapped.
pub(crate) fn eh_frame(
    source: &crate::ModuleInput,
    output: &LaidOutModule,
) -> Result<Option<crate::EhManifest>, RelinkError> {
    let Some(ranges) = loader::formats::eh_ranges::ranges(&source.image, &source.bytes)? else {
        return Ok(None);
    };
    let bias = output.base.wrapping_sub(output.original_base);
    Ok(Some(crate::EhManifest {
        header_address: ranges.header_address.wrapping_add(bias),
        header_size: ranges.header_size,
        frame_address: ranges.frame_address.wrapping_add(bias),
        frame_size: ranges.frame_size,
    }))
}

/// The mapped address a pointer tag names. A present tag counts even when its value is 0: every
/// PS4 module's `DT_INIT` is 0, its init routine sitting at the module's first byte, and the
/// runtime linker calls `base + value` whenever the tag exists.
pub(crate) fn dynamic_address(
    source: &crate::ModuleInput,
    output: &LaidOutModule,
    tag: i64,
) -> Option<u64> {
    source
        .image
        .dynamic
        .entries
        .iter()
        .find_map(|(found, address)| (*found == tag).then_some(*address))
        .map(|address| address + output.base - output.original_base)
}
