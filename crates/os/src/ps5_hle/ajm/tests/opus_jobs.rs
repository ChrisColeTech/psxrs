//! Opus jobs: the initialization parameters, sized packets over split buffers, and the forms
//! psxrs does not decode.

use super::{BUFFER, Fixture, INFO, INPUT, PCM, RESULT};
use crate::ps5_hle::ajm::Ajm;
use crate::ps5_hle::ajm::host::CodecKind;

#[test]
fn opus_initializes_then_decodes_sized_packets_split_over_buffers() {
    let f = Fixture::new();
    let instance = f.instance(24, 2 | 2 << 7);
    f.put(INPUT, &[2, 0, 0, 0, 0x80, 0xbb, 0, 0, 0, 0, 0, 0]);
    assert_eq!(f.call(Ajm::batch_initialize, &[BUFFER, 0x400, INFO]), 0);
    let initialize = [INFO, instance, INPUT, 12, RESULT];
    assert_eq!(f.call(Ajm::job_initialize, &initialize), 0);
    // Two CELT 20 ms packets (TOC config 31, one frame: 960 samples), split over two inputs.
    f.put(INPUT + 0x100, &[3, 0, 0xf8, 0x10, 0x20]);
    f.put(INPUT + 0x200, &[2, 0, 0xf8, 0x30]);
    let list = [INPUT + 0x100, 5, INPUT + 0x200, 4].map(u64::to_le_bytes);
    f.put(INPUT + 0x300, &list.concat());
    let outputs = [PCM, 960 * 8, PCM + 0x10000, 960 * 8].map(u64::to_le_bytes);
    f.put(INPUT + 0x340, &outputs.concat());
    let split = [INFO, instance, INPUT + 0x300, 2, INPUT + 0x340, 2];
    let added = f.try_call(Ajm::job_decode_split, &split, &[RESULT + 0x40]);
    assert_eq!(added.unwrap(), 0);
    assert_eq!(f.word(INFO + 8), 48 + 32 + 4 * 16);
    assert_eq!(f.start().unwrap(), 0);
    assert_eq!(f.host.0.lock().unwrap()[..], [(CodecKind::Opus, 2, 48_000)]);
    assert_eq!(f.word(RESULT), 0, "initialized");
    assert_eq!(f.word(RESULT + 0x48), (2 * 960 * 8) << 32 | 9);
    assert_eq!((f.word(RESULT + 0x50), f.word(RESULT + 0x58)), (1920, 2));
    let float = |address| f32::from_bits(f.word(address) as u32);
    let both = (float(PCM), float(PCM + 0x10000));
    assert_eq!(both, (248.0 / 256.0, 248.0 / 256.0));
}

#[test]
fn opus_parameters_are_checked_and_multistream_stops_by_name() {
    let f = Fixture::new();
    let stereo = f.instance(24, 2);
    assert_eq!(f.call(Ajm::batch_initialize, &[BUFFER, 0x400, INFO]), 0);
    f.put(INPUT, &[3, 0, 0, 0, 0x80, 0xbb, 0, 0, 0, 0, 0, 0]);
    let initialize = [INFO, stereo, INPUT, 12, RESULT];
    assert_eq!(f.call(Ajm::job_initialize, &initialize), 0);
    f.put(PCM, &[0xf8, 0x10]);
    let decode = [INFO, stereo, PCM, 2, PCM + 0x100, 960 * 4];
    let added = f.try_call(Ajm::job_decode, &decode, &[RESULT + 0x40]);
    assert_eq!(added.unwrap(), 0);
    assert_eq!(f.call(Ajm::job_clear, &[INFO, 0x7777, RESULT + 0x80]), 0);
    assert_eq!(f.start().unwrap(), 0);
    let three = "three channels need family 1: INVALID_PARAMETER, FATAL";
    assert_eq!(f.word(RESULT), 0x8000_0004, "{three}");
    assert_eq!(f.word(RESULT + 0x40), 1, "never initialized");
    assert_eq!(f.word(RESULT + 0x80), 4, "no such instance");
    let six = f.instance(24, 8);
    f.put(INPUT, &[6, 0, 0, 0, 0x80, 0xbb, 0, 0, 1, 0, 0, 0]);
    assert_eq!(
        f.call(Ajm::job_initialize, &[INFO, six, INPUT, 12, RESULT]),
        0
    );
    let stop = f.start().expect_err("multistream");
    assert!(stop.to_string().contains("mapping family 1"), "{stop}");
}
