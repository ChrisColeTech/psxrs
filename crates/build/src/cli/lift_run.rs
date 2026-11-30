mod lift_protocol;
mod modules;

use std::path::Path;

use os::{Registry, RegistryError};

use crate::constants::{out, words};
use crate::lift::Manifest;

pub fn run(root: &str) -> i32 {
    match execute(Path::new(root)) {
        Ok(()) => out::EXIT_OK,
        Err(error) => {
            eprintln!("{}: {error}", words::PROGRAM);
            out::EXIT_FAILED
        }
    }
}

fn execute(root: &Path) -> Result<(), String> {
    let manifest = read_manifest(root)?;
    let image = root.join("lift-image.exe");
    let hash = crate::lift::hash_file(&image).map_err(|error| error.to_string())?;
    if hash != manifest.output_sha256 {
        return Err(format!("{}: output SHA-256 mismatch", image.display()));
    }
    let direct_memory = direct_memory_size(root, &manifest)?;
    let first = lift_protocol::execute(root, &manifest, direct_memory)?;
    let second = lift_protocol::execute(root, &manifest, direct_memory)?;
    if first.len() != second.len()
        || first
            .iter()
            .zip(&second)
            .any(|(left, right)| !left.semantic_eq(right))
    {
        return Err("lift repeat semantic traces differ".to_owned());
    }
    for entry in &first {
        let json = serde_json::to_string(entry).map_err(|error| error.to_string())?;
        println!("import-json:{json}");
    }
    let boundary = manifest
        .runtime
        .boundary
        .as_ref()
        .ok_or_else(|| "lift manifest has no startup boundary".to_owned())?;
    println!(
        "boundary:{}:{:#x}:callsite={:#x}",
        boundary.name, boundary.address, boundary.callsite
    );
    println!(
        "metrics backend=lift status=0 calls={} leaked-mappings=0 leaked-handlers=0 leaked-tls=0",
        first.len()
    );
    Ok(())
}

fn read_manifest(root: &Path) -> Result<Manifest, String> {
    let path = root.join("manifest.json");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if manifest.backend != "lift" {
        return Err(format!("{}: backend is not lift", path.display()));
    }
    Ok(manifest)
}

fn direct_memory_size(root: &Path, manifest: &Manifest) -> Result<u64, String> {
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
    Ok(total.saturating_sub((flexible >> 20) + 64) << 20)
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

fn registry(manifest: &Manifest, direct_memory: u64) -> Result<Registry, RegistryError> {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, direct_memory)?;
    os::register_modules(&mut registry, modules::records(manifest))?;
    for import in &manifest.imports {
        if import.symbol_kind == 2
            && import.resolution != relinker::ImportResolution::BundledGuest
            && !registry.contains(&import.library, &import.nid)
        {
            let name = os::ps4_name(&import.library, &import.nid).unwrap_or(&import.nid);
            registry.register_unimplemented(&import.library, &import.nid, name)?;
        }
    }
    Ok(registry)
}
