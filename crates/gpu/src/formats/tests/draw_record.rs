use super::{DrawRecord, TargetImage};
use crate::model::{Draw, Indices};

fn record() -> DrawRecord {
    DrawRecord {
        pixel: 0x1234_5678_9abc_def0,
        number: 7,
        draw: Draw {
            indices: Indices::Buffer {
                address: 0x2_0000_4000,
                wide: true,
                first: 3,
            },
            count: 6,
            instances: 1,
        },
        registers: vec![1, 2, 3, 0xffff_ffff],
        targets: vec![
            TargetImage {
                address: 0x5000_0000,
                plane: 0,
                width: 2,
                height: 1,
                format: 97,
                levels: 1,
                layers: 1,
                depth: false,
                drawn: true,
                texels: vec![9; 16],
                stencil: Vec::new(),
            },
            TargetImage {
                address: 0x6000_0000,
                plane: 0x6100_0000,
                width: 2,
                height: 1,
                format: 130,
                levels: 1,
                layers: 1,
                depth: true,
                drawn: false,
                texels: vec![1; 8],
                stencil: vec![0x80, 0x01],
            },
        ],
        blobs: vec![(0x4000, vec![5; 0x4000]), (0x10_0000, vec![6; 3])],
    }
}

#[test]
fn a_draw_record_reads_back_as_it_was_written() {
    let record = record();
    let bytes = record.to_bytes();
    assert_eq!(&bytes[..8], b"PSXRSDR1");
    assert_eq!(DrawRecord::from_bytes(&bytes), Ok(record));
}

#[test]
fn generated_and_narrow_indices_keep_their_kind() {
    for indices in [
        Indices::Generated,
        Indices::Buffer {
            address: 0x8000,
            wide: false,
            first: 0,
        },
    ] {
        let mut record = record();
        record.draw.indices = indices;
        let read = DrawRecord::from_bytes(&record.to_bytes()).expect("a record");
        assert_eq!(read.draw.indices, indices);
    }
}

#[test]
fn a_cut_record_names_the_byte_and_the_field() {
    let bytes = record().to_bytes();
    let error = DrawRecord::from_bytes(&bytes[..bytes.len() - 1]).expect_err("cut short");
    assert!(error.contains("a draw record at byte"), "{error}");
    assert!(error.contains("field blob: cut short"), "{error}");
    let error = DrawRecord::from_bytes(&bytes[..30]).expect_err("cut short");
    assert!(error.contains("field index address"), "{error}");
}

#[test]
fn another_files_magic_is_refused() {
    let mut bytes = record().to_bytes();
    bytes[7] = b'9';
    let error = DrawRecord::from_bytes(&bytes).expect_err("not a draw record");
    assert_eq!(
        error,
        "a draw record at byte 0x0, field magic: not PSXRSDR1"
    );
}
