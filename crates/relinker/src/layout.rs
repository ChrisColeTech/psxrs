use crate::constants::{IMAGE_BASE, MODULE_ALIGNMENT};
use crate::{ModuleInput, RelinkError};

#[derive(Clone, Debug)]
pub struct SegmentImage {
    pub guest_address: u64,
    pub mapped_address: u64,
    pub flags: u32,
    pub file_size: usize,
    pub patch_ranges: Vec<(usize, usize)>,
    pub append_cursor: Option<usize>,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct LaidOutModule {
    pub path: String,
    pub main: bool,
    pub original_base: u64,
    pub base: u64,
    pub entry: u64,
    pub tls_slot: Option<u64>,
    pub tls: Option<crate::TlsManifest>,
    pub segments: Vec<SegmentImage>,
}

pub fn select(module: &ModuleInput, next: u64) -> Result<LaidOutModule, RelinkError> {
    let mut loads: Vec<_> = module
        .image
        .segments
        .iter()
        .filter(|segment| segment.loaded())
        .collect();
    loads.sort_by_key(|segment| segment.address);
    let Some(first) = loads.first() else {
        return Err(RelinkError::new(&module.path, 0, "PT_LOAD", "none present"));
    };
    let original_base = first.address;
    let fixed = module.main && module.image.elf_type == loader::constants::ET_SCE_EXEC;
    let base = if fixed {
        original_base
    } else {
        align(next.max(IMAGE_BASE), MODULE_ALIGNMENT)?
    };
    let delta = base.checked_sub(original_base).ok_or_else(|| {
        RelinkError::new(&module.path, original_base, "module base", "negative delta")
    })?;
    let mut segments = Vec::with_capacity(loads.len());
    for segment in loads {
        let end = segment
            .offset
            .checked_add(segment.file_size)
            .ok_or_else(|| range_error(module, segment.offset))?;
        let source = module
            .bytes
            .get(segment.offset as usize..end as usize)
            .ok_or_else(|| range_error(module, segment.offset))?;
        let memory_size = usize::try_from(segment.memory_size)
            .map_err(|_| range_error(module, segment.offset))?;
        let mut bytes = vec![0; memory_size];
        bytes[..source.len()].copy_from_slice(source);
        segments.push(SegmentImage {
            guest_address: segment.address,
            mapped_address: segment.address.checked_add(delta).ok_or_else(|| {
                RelinkError::new(&module.path, segment.address, "mapped address", "overflow")
            })?,
            flags: segment.flags,
            file_size: source.len(),
            patch_ranges: Vec::new(),
            append_cursor: None,
            bytes,
        });
    }
    let entry = module.image.entry.checked_add(delta).ok_or_else(|| {
        RelinkError::new(
            &module.path,
            module.image.entry,
            "entry address",
            "overflow",
        )
    })?;
    // A PT_TLS header of no size is a module without a TLS block (GTA VI's
    // `libSceNpCppWebApi.prx` carries one: every field 0, alignment included).
    let tls = module
        .image
        .segments
        .iter()
        .find(|segment| segment.kind == loader::constants::PT_TLS && segment.memory_size != 0)
        .map(|segment| crate::TlsManifest {
            module_id: 0,
            image: segment.address + delta,
            file_size: segment.file_size,
            memory_size: segment.memory_size,
            alignment: segment.alignment,
            offset_from_tcb: 0,
        });
    Ok(LaidOutModule {
        path: module.path.clone(),
        main: module.main,
        original_base,
        base,
        entry,
        tls_slot: None,
        tls,
        segments,
    })
}

pub fn check_overlap(
    existing: &[LaidOutModule],
    candidate: &LaidOutModule,
) -> Result<(), RelinkError> {
    for left in existing {
        for left_segment in &left.segments {
            for right in &candidate.segments {
                let left_end = left_segment.mapped_address + left_segment.bytes.len() as u64;
                let right_end = right.mapped_address + right.bytes.len() as u64;
                if left_segment.mapped_address < right_end && right.mapped_address < left_end {
                    return Err(RelinkError::new(
                        &candidate.path,
                        right.mapped_address,
                        "module layout",
                        format!(
                            "overlaps {} at {:#x}",
                            left.path, left_segment.mapped_address
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

pub fn end(module: &LaidOutModule) -> Result<u64, RelinkError> {
    let highest = module
        .segments
        .iter()
        .map(|segment| {
            segment
                .mapped_address
                .saturating_add(segment.bytes.len() as u64)
        })
        .max()
        .unwrap_or(module.base);
    align(highest, MODULE_ALIGNMENT)
}

fn align(value: u64, alignment: u64) -> Result<u64, RelinkError> {
    value
        .checked_add(alignment - 1)
        .map(|sum| sum & !(alignment - 1))
        .ok_or_else(|| RelinkError::new("layout", value, "alignment", "overflow"))
}

fn range_error(module: &ModuleInput, offset: u64) -> RelinkError {
    RelinkError::new(
        &module.path,
        offset,
        "segment range",
        "outside source bytes",
    )
}
