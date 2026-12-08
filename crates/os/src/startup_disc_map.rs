//! libSceDiscMap: whether file ranges are on the hard disk or still on a disc. An installed
//! title has no disc-map bitmap, so the range queries answer NO_BITMAP_INFO and write nothing;
//! the caller then reads the file normally. `sceDiscMapGetPackageSize` and `ioKMruft1ek`
//! (`Func_8A828CAEE7EDD5E9`) are the bitmap queries. `fJgP+wqifno` (`Func_7C980FFB0AA27E7A`) is
//! the location query `(path, offset, nbytes, flags *, ret1 *, ret2 *)`: with no bitmap the
//! whole range is on the HDD, so every output is zero and it returns 0.
//! reference-matched: shadPS4Plus `src/core/libraries/disc_map/disc_map.cpp`
//! (`sceDiscMapIsRequestOnHDD`, `Func_8A828CAEE7EDD5E9` = `ioKMruft1ek`),
//! `disc_map_codes.h:6`; AnyPS5-ps4 `core/libs/prx/libSceDiscMap/Export.cpp`; PS4Recomp
//! `libSceDiscMap/ps4_disc_map.c` (`Func_7C980FFB0AA27E7A` zeroes the three outputs).

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceDiscMap";
const NO_BITMAP_INFO: u64 = 0x8110_0004;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        LIBRARY,
        "lbQKqsERhtE",
        "sceDiscMapIsRequestOnHDD",
        4,
        Arc::new(|_| Ok(Value::Integer(NO_BITMAP_INFO))),
    )?;
    registry.register(
        LIBRARY,
        "ioKMruft1ek",
        "sceDiscMapUnknownIoKM",
        Arc::new(|_| Ok(Value::Integer(NO_BITMAP_INFO))),
    )?;
    registry.register_with_arity(
        LIBRARY,
        "fJgP+wqifno",
        "sceDiscMapUnknownLocation",
        6,
        Arc::new(location),
    )
}

/// `Func_7C980FFB0AA27E7A`: the three output dwords (`flags` at argument 3, `ret1` at 4, `ret2`
/// at 5) are zeroed when their pointer is not null; a null one is skipped, as the reference skips
/// it. The range is on the HDD, so the answer is success.
fn location(args: &dyn Args) -> Result<Value, RegistryError> {
    for index in 3..6 {
        let output = args.integer(index).unwrap_or(0);
        if output != 0 {
            args.write_memory(output, &0u32.to_le_bytes())?;
        }
    }
    Ok(Value::Integer(0))
}
