//! libSceDiscMap: whether file ranges are on the hard disk or still on a disc. An installed
//! title has no disc-map bitmap, so both range queries answer NO_BITMAP_INFO and write nothing;
//! the caller then reads the file normally. reference-matched (both references agree):
//! shadPS4Plus `src/core/libraries/disc_map/disc_map.cpp` (`sceDiscMapIsRequestOnHDD`,
//! `Func_8A828CAEE7EDD5E9` = `ioKMruft1ek`), `disc_map_codes.h:6`; AnyPS5-ps4
//! `core/libs/prx/libSceDiscMap/Export.cpp`. The calls the references disagree on stay
//! unimplemented by name.

use std::sync::Arc;

use crate::{Registry, RegistryError, Value};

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
    )
}
