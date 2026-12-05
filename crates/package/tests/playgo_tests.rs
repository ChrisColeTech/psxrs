use package::formats::playgo::{self, PlayGoChunk};
use package::model::error::Reason;

/// A `playgo-chunk.dat` laid out like Estival's: header 0x100, two chunk attributes at 0x100,
/// mchunk lists at 0x140, labels at 0x150, three mchunk attributes at 0x160.
fn file() -> Vec<u8> {
    let mut data = vec![0u8; 0x190];
    data[..4].copy_from_slice(b"plgo");
    data[0x0a..0x0c].copy_from_slice(&2u16.to_le_bytes());
    data[0x0c..0x0e].copy_from_slice(&3u16.to_le_bytes());
    data[0x10..0x14].copy_from_slice(&0x190u32.to_le_bytes());
    for (index, (offset, length)) in [
        (0x100u32, 0x40u32),
        (0x140, 6),
        (0x150, 0x10),
        (0x160, 0x30),
    ]
    .into_iter()
    .enumerate()
    {
        let at = 0xc0 + index * 8;
        data[at..at + 4].copy_from_slice(&offset.to_le_bytes());
        data[at + 4..at + 8].copy_from_slice(&length.to_le_bytes());
    }
    // chunk 0: locus 3, English mask, mchunks [0, 2], label "boot"; chunk 1: mchunk [1], "rest".
    for (chunk, (locus, mask, count, list, label)) in
        [(3u8, 1u64 << 62, 2u16, 0u32, 0u32), (0, u64::MAX, 1, 4, 5)]
            .into_iter()
            .enumerate()
    {
        let at = 0x100 + chunk * 32;
        data[at + 2] = locus;
        data[at + 14..at + 16].copy_from_slice(&count.to_le_bytes());
        data[at + 16..at + 24].copy_from_slice(&mask.to_le_bytes());
        data[at + 24..at + 28].copy_from_slice(&list.to_le_bytes());
        data[at + 28..at + 32].copy_from_slice(&label.to_le_bytes());
    }
    for (slot, id) in [0u16, 2, 1].into_iter().enumerate() {
        data[0x140 + slot * 2..0x142 + slot * 2].copy_from_slice(&id.to_le_bytes());
    }
    data[0x150..0x15a].copy_from_slice(b"boot\0rest\0");
    // mchunk sizes; the top 16 bits of each size word are not part of the size.
    for (id, size) in [0x1000u64, 0x20000, 0x300].into_iter().enumerate() {
        let at = 0x160 + id * 16 + 8;
        data[at..at + 8].copy_from_slice(&(size | 0xabcd << 48).to_le_bytes());
    }
    data
}

#[test]
fn chunks_carry_locus_mask_label_and_mchunk_sizes() {
    let parsed = playgo::parse("playgo-chunk.dat", &file()).expect("parse");
    assert_eq!(parsed.file_size, 0x190);
    assert_eq!(
        parsed.chunks,
        vec![
            PlayGoChunk {
                required_locus: 3,
                language_mask: 1 << 62,
                label: "boot".into(),
                total_size: 0x1300,
            },
            PlayGoChunk {
                required_locus: 0,
                language_mask: u64::MAX,
                label: "rest".into(),
                total_size: 0x20000,
            },
        ]
    );
}

/// A PS5 package's file says `plgx` and has the same layout: the same file reads the same.
#[test]
fn ps5_files_have_the_same_layout() {
    let mut ps5 = file();
    ps5[..4].copy_from_slice(b"plgx");
    let parsed = playgo::parse("playgo-chunk.dat", &ps5).expect("plgx");
    assert_eq!(
        parsed,
        playgo::parse("playgo-chunk.dat", &file()).expect("plgo")
    );
}

#[test]
fn inconsistent_files_are_refused_by_field() {
    let mut magic = file();
    magic[0] = b'x';
    let error = playgo::parse("f", &magic).expect_err("magic");
    assert!(matches!(error.reason, Reason::BadMagic { .. }));

    let error = playgo::parse("f", &file()[..0x80]).expect_err("short");
    assert_eq!(
        (error.field.as_str(), error.reason),
        ("playgo header", Reason::Truncated)
    );

    let mut size = file();
    size[0x10..0x14].copy_from_slice(&0x1000u32.to_le_bytes());
    let error = playgo::parse("f", &size).expect_err("size");
    assert_eq!(error.reason, Reason::FieldOutOfRange);

    let mut table = file();
    table[0xdc..0xe0].copy_from_slice(&0x100u32.to_le_bytes());
    let error = playgo::parse("f", &table).expect_err("table");
    assert_eq!(error.field, "playgo mchunk attributes");

    let mut id = file();
    id[0x142..0x144].copy_from_slice(&3u16.to_le_bytes());
    let error = playgo::parse("f", &id).expect_err("id");
    assert_eq!(
        (error.field.as_str(), error.offset),
        ("playgo chunk mchunk id", 0x142)
    );

    let mut label = file();
    label[0x159] = b'x';
    label[0x15a..0x160].fill(b'x');
    let error = playgo::parse("f", &label).expect_err("label");
    assert_eq!(error.field, "playgo chunk label");
}

/// Opt-in: every DUMPS title's file parses (`PSXRS_DUMP_PS4_PLAYGO` names a folder to search).
#[test]
fn real_files_parse() {
    let Some(root) = std::env::var_os("PSXRS_DUMP_PS4_PLAYGO") else {
        return;
    };
    let mut found = 0;
    for title in std::fs::read_dir(root).expect("dumps").flatten() {
        for source in std::fs::read_dir(title.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = source.path().join("sce_sys/playgo-chunk.dat");
            if let Ok(bytes) = std::fs::read(&path) {
                let parsed = playgo::parse(&path.to_string_lossy(), &bytes).expect("parse");
                assert_eq!(parsed.file_size as usize, bytes.len());
                assert!(!parsed.chunks.is_empty());
                found += 1;
            }
        }
    }
    assert!(found > 0);
}
