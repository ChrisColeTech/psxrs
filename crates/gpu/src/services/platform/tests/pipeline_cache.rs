use super::{Maker, unwrap, wrap};

const MAKER: Maker = Maker {
    vendor: 0x10de,
    device: 0x2b85,
    driver: 0x8c00_0000,
    uuid: [7; 16],
};

/// A driver payload with a Vulkan header (version ONE) for `maker`, then some data.
fn payload(maker: &Maker) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&32u32.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&maker.vendor.to_le_bytes());
    bytes.extend_from_slice(&maker.device.to_le_bytes());
    bytes.extend_from_slice(&maker.uuid);
    bytes.extend_from_slice(b"pipelines");
    bytes
}

#[test]
fn a_file_made_by_this_device_and_driver_round_trips() {
    let data = payload(&MAKER);
    let file = wrap(&MAKER, &data);
    assert_eq!(unwrap(&MAKER, &file), Ok(data.as_slice()));
}

/// Every stale, foreign or damaged file is refused, so the driver never sees it.
#[test]
fn stale_foreign_or_damaged_files_are_refused() {
    let data = payload(&MAKER);
    let good = wrap(&MAKER, &data);
    let mut cases: Vec<(&str, Vec<u8>, Maker)> = Vec::new();
    cases.push(("not a psxrs pipeline cache", b"VKCACHE!".to_vec(), MAKER));
    let mut format = good.clone();
    format[8] = 9;
    cases.push(("format 9", format, MAKER));
    let other_driver = Maker {
        driver: 0x8c01_0000,
        ..MAKER
    };
    cases.push(("made by driver", good.clone(), other_driver));
    cases.push(("its length", good[..good.len() - 1].to_vec(), MAKER));
    let mut damaged = good.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    cases.push(("do not match their hash", damaged, MAKER));
    let mut version = payload(&MAKER);
    version[4] = 2;
    cases.push(("version ONE", wrap(&MAKER, &version), MAKER));
    let other_gpu = Maker {
        device: 0x2204,
        ..MAKER
    };
    cases.push(("another GPU", good.clone(), other_gpu));
    let other_vendor = Maker {
        vendor: 0x1002,
        ..MAKER
    };
    cases.push(("another GPU", good.clone(), other_vendor));
    let other_build = Maker {
        uuid: [8; 16],
        ..MAKER
    };
    cases.push(("pipelineCacheUUID", good, other_build));
    for (why, bytes, maker) in cases {
        let refused = unwrap(&maker, &bytes).expect_err(why);
        assert!(refused.contains(why), "{why}: {refused}");
    }
}
