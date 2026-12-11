#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const EINVAL: u64 = 0x8002_0016;

/// `sceKernelSetPrtAperture` stores a 16 KiB-aligned range inside the PRT area and
/// `sceKernelGetPrtAperture` answers it; an id outside `[0, 3)` or a misaligned range is EINVAL.
#[test]
fn an_aperture_round_trips_and_a_bad_id_is_einval() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let set = |id, address, size| {
        query(
            &registry,
            "libkernel",
            "BohYr-F7-is",
            vec![id, address, size],
            &memory,
        )
    };
    assert_eq!(set(3, 0x10_0000_0000, 0x8000), EINVAL);
    assert_eq!(set(0, 0x10_0000_2000, 0x8000), EINVAL);
    assert_eq!(set(0, 0x10_0000_0000, 0x8000), 0);
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "L0v2Go5jOuM",
            vec![0, 0x1020, 0x1028],
            &memory,
        ),
        0
    );
    let bytes = memory.lock().expect("memory");
    assert_eq!(
        u64::from_le_bytes(bytes[0x20..0x28].try_into().expect("address")),
        0x10_0000_0000
    );
    assert_eq!(
        u64::from_le_bytes(bytes[0x28..0x30].try_into().expect("size")),
        0x8000
    );
    drop(bytes);
    assert_eq!(
        query(
            &registry,
            "libkernel",
            "L0v2Go5jOuM",
            vec![7, 0x1020, 0x1028],
            &memory,
        ),
        EINVAL
    );
}
