//! The loaded-module table and `sceKernelGetModuleInfoFromAddr`: the module whose mapped range holds
//! an address, reported as `OrbisKernelModuleInfoEx` (424 bytes: name, TLS, init/fini, unwind
//! header and records, up to four segments). reference-matched: shadPS4Plus
//! `src/core/libraries/kernel/process.cpp:125-144` (flags, errors), `src/core/module.h:14-52`
//! (layout), `src/core/module.cpp:130-140,377-380,462-480` (segment and name values),
//! `linker.cpp:204-212` (lookup by mapped range).

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const NO_SUCH: u64 = 0x8002_0003;
const INFO_SIZE: usize = 424;
const NAME_LENGTH: usize = 256;
const MAX_SEGMENTS: usize = 4;

/// One loaded module as the runtime mapped it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleRecord {
    pub name: String,
    /// `(address, size, ELF p_flags)` per loaded segment, in program-header order.
    pub segments: Vec<(u64, u64, u32)>,
    /// `(module id, init image address, init size, size, offset from TCB, alignment)`.
    pub tls: Option<(u32, u64, u32, u32, u32, u32)>,
    pub init: u64,
    pub fini: u64,
    /// `(header address, header size, records address, records size)`.
    pub eh_frame: Option<(u64, u32, u64, u32)>,
    /// A module the title loads is reported only while it is loaded.
    pub gate: crate::late_modules::LoadGate,
}

impl ModuleRecord {
    fn contains(&self, address: u64) -> bool {
        if !self.gate.is_open() {
            return false;
        }
        let low = self.segments.iter().map(|segment| segment.0).min();
        let high = self
            .segments
            .iter()
            .map(|segment| segment.0 + segment.1)
            .max();
        matches!((low, high), (Some(low), Some(high)) if address >= low && address < high)
    }

    /// The `OrbisKernelModuleInfoEx` bytes.
    pub fn info(&self) -> Vec<u8> {
        let mut out = vec![0u8; INFO_SIZE];
        put(&mut out, 0, &(INFO_SIZE as u64).to_le_bytes());
        let name = self.name.as_bytes();
        let length = name.len().min(NAME_LENGTH - 1);
        out[8..8 + length].copy_from_slice(&name[..length]);
        if let Some((index, image, init_size, size, offset, align)) = self.tls {
            put(&mut out, 268, &index.to_le_bytes());
            put(&mut out, 272, &image.to_le_bytes());
            for (at, value) in [(280, init_size), (284, size), (288, offset), (292, align)] {
                put(&mut out, at, &value.to_le_bytes());
            }
        }
        put(&mut out, 296, &self.init.to_le_bytes());
        put(&mut out, 304, &self.fini.to_le_bytes());
        if let Some((header, header_size, frame, frame_size)) = self.eh_frame {
            put(&mut out, 328, &header.to_le_bytes());
            put(&mut out, 336, &frame.to_le_bytes());
            put(&mut out, 344, &header_size.to_le_bytes());
            put(&mut out, 348, &frame_size.to_le_bytes());
        }
        let segments = self.segments.iter().take(MAX_SEGMENTS);
        for (index, (address, size, flags)) in segments.enumerate() {
            let at = 352 + index * 16;
            put(&mut out, at, &address.to_le_bytes());
            put(&mut out, at + 8, &(*size as u32).to_le_bytes());
            put(&mut out, at + 12, &flags.to_le_bytes());
        }
        let count = self.segments.len().min(MAX_SEGMENTS) as u32;
        put(&mut out, 416, &count.to_le_bytes());
        out
    }
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Registers the module queries over the modules the runtime loaded.
pub fn register_modules(
    registry: &mut Registry,
    modules: Vec<ModuleRecord>,
) -> Result<(), RegistryError> {
    let modules = Arc::new(modules);
    registry.register(
        "libkernel",
        "f7KBOafysXo",
        "sceKernelGetModuleInfoFromAddr",
        Arc::new(move |args| {
            let address = args.integer(0).unwrap_or(0);
            let flags = args.integer(1).unwrap_or(0) as u32 as i32;
            let output = args.integer(2).unwrap_or(0);
            if flags >= 3 {
                if output != 0 {
                    args.write_memory(output, &[0u8; INFO_SIZE])?;
                }
                return Ok(Value::Integer(INVALID));
            }
            if output == 0 {
                return Ok(Value::Integer(FAULT));
            }
            let Some(module) = modules.iter().find(|module| module.contains(address)) else {
                return Ok(Value::Integer(NO_SUCH));
            };
            args.write_memory(output, &module.info())?;
            Ok(Value::Integer(0))
        }),
    )
}
