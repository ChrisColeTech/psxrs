//! The add-on content calls for a console with none installed (this runtime installs no add-on:
//! `sceAppContentGetAddcontInfoList` reports zero).
//!
//! - `AddcontMount(service, label *, mountPoint *)`, `AddcontDelete(service, label *)`,
//!   `AddcontEnqueueDownload(service, label *)`, `GetAddcontDownloadProgress(service, label *,
//!   progress *)`: the label (17 bytes, 3 of padding) is read and its padding must be zero, else
//!   PARAMETER (as a null label, a null mount point or progress); then NOT_FOUND, since no
//!   add-on has that label. Nothing is written.
//! - `AddcontUnmount(mountPoint *)`: the 16-byte point is read (null or unreadable is
//!   PARAMETER); no add-on is ever mounted, so it is NOT_FOUND.
//!
//! Every call is NOT_INITIALIZED before `sceAppContentInitialize`. The padding check applies to
//! titles built with SDK 1.50 (Mount, EnqueueDownload) or 3.50 (Delete, Progress) and later;
//! GTA VI's is 18.00 (`param.json` `sdkVersion`), and no older title imports these calls.
//!
//! reference-matched: AnyPS5 `libSceAppContent/Export.cpp:40-58,187-228,439-462` (the order of
//! the checks, the codes, the label and mount point layouts, `SceTypes.hpp:1531-1534,1893`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{NOT_INITIALIZED, PARAMETER};
use crate::{Args, Registry, RegistryError, Value};

const LIBRARY: &str = "libSceAppContent";
const NOT_FOUND: u64 = 0x80d9_0005;
const LABEL_BYTES: usize = 20;
const LABEL_PADDING: usize = 17;
const MOUNT_POINT_BYTES: usize = 16;

/// What a call is given: which argument is the label, and which (if any) must be non-null.
#[derive(Clone, Copy)]
struct Shape {
    label: usize,
    output: Option<usize>,
}

pub(super) fn register(
    registry: &mut Registry,
    initialized: &Arc<AtomicBool>,
) -> Result<(), RegistryError> {
    let rows: [(&str, &str, usize, Shape); 4] = [
        (
            "VANhIWcqYak",
            "sceAppContentAddcontMount",
            3,
            shape(1, Some(2)),
        ),
        (
            "ZiATpP9gEkA",
            "sceAppContentAddcontDelete",
            2,
            shape(1, None),
        ),
        (
            "7gxh+5QubhY",
            "sceAppContentAddcontEnqueueDownload",
            2,
            shape(1, None),
        ),
        (
            "5bvvbUSiFs4",
            "sceAppContentGetAddcontDownloadProgress",
            3,
            shape(1, Some(2)),
        ),
    ];
    for (nid, name, arity, shape) in rows {
        let initialized = Arc::clone(initialized);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            arity,
            Arc::new(move |args| {
                if !initialized.load(Ordering::SeqCst) {
                    return Ok(Value::Integer(NOT_INITIALIZED));
                }
                Ok(Value::Integer(no_addon(args, shape)))
            }),
        )?;
    }
    let initialized = Arc::clone(initialized);
    registry.register_with_arity(
        LIBRARY,
        "3rHWaV-1KC4",
        "sceAppContentAddcontUnmount",
        1,
        Arc::new(move |args| {
            if !initialized.load(Ordering::SeqCst) {
                return Ok(Value::Integer(NOT_INITIALIZED));
            }
            let point = args.integer(0).unwrap_or(0);
            let mut bytes = [0u8; MOUNT_POINT_BYTES];
            if point == 0 || args.read_memory(point, &mut bytes).is_err() {
                return Ok(Value::Integer(PARAMETER));
            }
            Ok(Value::Integer(NOT_FOUND))
        }),
    )
}

const fn shape(label: usize, output: Option<usize>) -> Shape {
    Shape { label, output }
}

/// PARAMETER for a null output or a bad label, else NOT_FOUND: no add-on is installed.
fn no_addon(args: &dyn Args, shape: Shape) -> u64 {
    let null = |index: usize| args.integer(index).unwrap_or(0) == 0;
    if shape.output.is_some_and(null) {
        return PARAMETER;
    }
    let label = args.integer(shape.label).unwrap_or(0);
    let mut bytes = [0u8; LABEL_BYTES];
    if label == 0 || args.read_memory(label, &mut bytes).is_err() {
        return PARAMETER;
    }
    if bytes[LABEL_PADDING..].iter().any(|byte| *byte != 0) {
        return PARAMETER;
    }
    NOT_FOUND
}
