//! A compute record's file (`gpu::formats::compute_record`, docs/waves/W2c.md §3): what is
//! written reads back the same, and a file cut short or of another kind is refused by field.
#![allow(clippy::expect_used, clippy::panic)]

use gpu::formats::compute_record::ComputeRecord;

fn record() -> ComputeRecord {
    ComputeRecord {
        group: [16, 16, 1],
        resources: 0x0000_0098,
        groups: [120, 68, 1],
        dispatch: 16,
        user: vec![0x1000, 0x2000_0000, 7],
        code: vec![0xbf, 0x81, 0x00, 0x00],
        blobs: vec![
            (0x8_0000_0000, vec![1; 0x4000]),
            (0x8_0001_0000, vec![2; 0x8000]),
        ],
    }
}

#[test]
fn a_record_reads_back_as_it_was_written() {
    let record = record();
    let bytes = record.to_bytes();
    assert_eq!(&bytes[..8], b"PSXRSCR1");
    assert_eq!(ComputeRecord::from_bytes(&bytes).expect("reads"), record);
}

#[test]
fn a_record_cut_short_is_refused_by_its_field() {
    let bytes = record().to_bytes();
    let cut = ComputeRecord::from_bytes(&bytes[..bytes.len() - 1]).expect_err("cut");
    assert!(cut.contains("field blob"), "{cut}");
    let mut other = bytes.clone();
    other[0] = b'X';
    let wrong = ComputeRecord::from_bytes(&other).expect_err("magic");
    assert!(wrong.contains("field magic"), "{wrong}");
}
