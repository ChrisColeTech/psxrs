//! `sceLibcHeapGetTraceInfo` (`libSceLibcInternalExt`): fills the caller's heap trace info with
//! no segment-info callback and pointers to the mspace atomic-id mask and the 64-entry mstate
//! table, both zero (no heap is traced), kept in one guest page mapped on first use so the
//! pointers stay valid. Layout: size u64 (+0x00, the caller's), flag u32 (+0x08, the caller's),
//! getSegmentInfo u32 (+0x0c), mask pointer (+0x10), table pointer (+0x18).
//! reference-matched (all three agree): shadPS4Plus `kernel/kernel.cpp:146-161,285-286`;
//! PS4Recomp `runtime/modules/libkernel/ps4_kernel_sys.c:626-650`; AnyPS5-ps4
//! `libSceLibcInternal/Export.cpp:116-118`.

mod reports;

use std::sync::{Arc, Mutex};

use crate::{Registry, RegistryError, Value};

const PAGE: u64 = 0x4000;
const READ_WRITE: u32 = 3;
const SEGMENT_INFO: u64 = 0x0c;
const MASK_POINTER: u64 = 0x10;
const TABLE_POINTER: u64 = 0x18;
/// The table follows the 8-byte mask in the page.
const TABLE_OFFSET: u64 = 8;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    reports::register(registry)?;
    let page = Arc::new(Mutex::new(None::<u64>));
    registry.register_with_arity(
        "libSceLibcInternalExt",
        "NWtTN10cJzE",
        "sceLibcHeapGetTraceInfo",
        1,
        Arc::new(move |args| {
            let info = args.integer(0).unwrap_or(0);
            if info == 0 {
                return Ok(Value::Integer(0));
            }
            let mut page = page.lock().map_err(|_| {
                RegistryError::new("sceLibcHeapGetTraceInfo", "state", "lock poisoned")
            })?;
            let base = match *page {
                Some(base) => base,
                None => {
                    let base = args.map_memory(0, PAGE, READ_WRITE, 0, u64::MAX, PAGE)?;
                    *page = Some(base);
                    base
                }
            };
            args.write_memory(info + SEGMENT_INFO, &0u32.to_le_bytes())?;
            args.write_memory(info + MASK_POINTER, &base.to_le_bytes())?;
            let table = base + TABLE_OFFSET;
            args.write_memory(info + TABLE_POINTER, &table.to_le_bytes())?;
            Ok(Value::Integer(0))
        }),
    )
}
