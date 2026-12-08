use crate::RuntimeError;
use crate::package::LoadedPackage;
#[cfg(windows)]
use crate::package::ThreadLocal;

#[cfg(windows)]
pub(crate) fn thread_local(package: &LoadedPackage) -> Result<ThreadLocal, RuntimeError> {
    let total = package
        .manifest
        .modules
        .iter()
        .filter_map(|module| module.tls.as_ref())
        .map(|tls| tls.offset_from_tcb.unsigned_abs())
        .max()
        .unwrap_or(0);
    let tcb_offset = usize::try_from(total)
        .map_err(|_| RuntimeError::new("static TLS", "size", "does not fit host"))?;
    let mut bytes = vec![0; tcb_offset + 0x100];
    let max_id = package
        .manifest
        .modules
        .iter()
        .filter_map(|module| module.tls.as_ref().map(|tls| tls.module_id))
        .max()
        .unwrap_or(0);
    let mut dtv = vec![0; max_id as usize + 1];
    let mut dtv_present = vec![false; max_id as usize + 1];
    for tls in package
        .manifest
        .modules
        .iter()
        .filter_map(|module| module.tls.as_ref())
    {
        let start = usize::try_from(tcb_offset as i64 + tls.offset_from_tcb)
            .map_err(|_| RuntimeError::new("static TLS", "offset", "outside block"))?;
        let file_size = usize::try_from(tls.file_size)
            .map_err(|_| RuntimeError::new("static TLS", "image", "too large"))?;
        let image = read_guest(package, tls.image, file_size)?;
        bytes[start..start + file_size].copy_from_slice(image);
        dtv[tls.module_id as usize] = start as u64;
        dtv_present[tls.module_id as usize] = true;
    }
    Ok(ThreadLocal {
        bytes,
        tcb_offset,
        dtv,
        dtv_present,
    })
}

pub(crate) fn direct_memory_size(package: &LoadedPackage) -> Result<u64, RuntimeError> {
    memory_sizes(package).map(|(direct, _)| direct)
}

pub(crate) fn memory_sizes(package: &LoadedPackage) -> Result<(u64, u64), RuntimeError> {
    let parameters = package
        .manifest
        .runtime
        .process_parameters
        .ok_or_else(|| RuntimeError::new("process parameters", "address", "not present"))?;
    let size = read_u64(package, parameters)?;
    let sdk = conditional_u64(package, size >= 0x18, parameters + 0x10)?;
    let memory = conditional_u64(package, size >= 0x48, parameters + 0x40)?;
    let memory_size = conditional_u64(package, memory != 0, memory)?;
    let flexible_pointer = conditional_u64(package, memory_size >= 0x18, memory + 0x10)?;
    let flexible = (flexible_pointer != 0)
        .then(|| read_u64(package, flexible_pointer))
        .transpose()?;
    let extended_two = parameter_flag(package, memory, memory_size, 0x28, 0x30)?;
    let flexible = flexible.unwrap_or(448 << 20);
    let flexible_mib = (flexible >> 20) + 64;
    let mut total_mib = 5_248u64;
    if (sdk as u32) < 0x0500_0000 && !extended_two {
        total_mib -= 128;
    }
    Ok((total_mib.saturating_sub(flexible_mib) << 20, flexible))
}

fn conditional_u64(
    package: &LoadedPackage,
    present: bool,
    address: u64,
) -> Result<u64, RuntimeError> {
    present
        .then(|| read_u64(package, address))
        .transpose()
        .map(|value| value.unwrap_or(0))
}

fn parameter_flag(
    package: &LoadedPackage,
    memory: u64,
    size: u64,
    offset: u64,
    required: u64,
) -> Result<bool, RuntimeError> {
    if memory == 0 || size < required {
        return Ok(false);
    }
    let pointer = read_u64(package, memory + offset)?;
    Ok(pointer != 0 && read_guest(package, pointer, 1)?[0] != 0)
}

fn read_u64(package: &LoadedPackage, address: u64) -> Result<u64, RuntimeError> {
    let mut value = [0; 8];
    value.copy_from_slice(read_guest(package, address, 8)?);
    Ok(u64::from_le_bytes(value))
}

fn read_guest(package: &LoadedPackage, address: u64, size: usize) -> Result<&[u8], RuntimeError> {
    package
        .modules
        .iter()
        .flat_map(|module| module.sections.iter().rev())
        .find_map(|section| {
            let offset = address.checked_sub(section.address)? as usize;
            section.bytes.get(offset..offset.checked_add(size)?)
        })
        .ok_or_else(|| {
            RuntimeError::new(
                "process parameters",
                format!("{address:#x}"),
                format!("{size} bytes outside mapped image"),
            )
        })
}
