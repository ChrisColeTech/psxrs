//! Cross-kind range tests for the bounded block scheduler.

use std::io::Write;

use super::read_profiled;
use crate::formats::inner::InnerImage;
use crate::model::naps::UBlock;
use crate::model::pfs_outer::OuterFileMap;

#[test]
fn range_crosses_stored_compressed_and_sparse_blocks() {
    let stored: Vec<u8> = (0..16).collect();
    let mut compressed = vec![0x80, 16];
    compressed.extend(16..32);
    let mut disk = stored.clone();
    disk.extend_from_slice(&compressed);
    let path = std::env::temp_dir().join(format!("psxrs-vfs-kinds-{}.bin", std::process::id()));
    let mut handle = std::fs::File::create(&path).expect("create fixture");
    handle.write_all(&disk).expect("write fixture");
    drop(handle);
    let blocks = vec![
        block(0, 0, 16, false),
        block(16, 16, 18, true),
        block(32, 0, 0, false),
    ];
    let image = InnerImage::test_image(blocks, 48);
    let map = OuterFileMap {
        size: disk.len() as u64,
        block_size: 64,
        blocks: vec![0],
    };
    let mut one = vec![0u8; 36];
    let used = read_profiled(
        path.to_str().expect("path"),
        0,
        &map,
        &image,
        8,
        &mut one,
        1,
    )
    .expect("serial read")
    .workers;
    assert_eq!(used, 1);
    let mut parallel = vec![0u8; 36];
    let used = read_profiled(
        path.to_str().expect("path"),
        0,
        &map,
        &image,
        8,
        &mut parallel,
        99,
    )
    .expect("parallel read")
    .workers;
    assert!((1..=3).contains(&used));
    assert_eq!(parallel, one);
    assert_eq!(&parallel[..8], &stored[8..]);
    assert_eq!(&parallel[8..24], &(16u8..32).collect::<Vec<_>>());
    assert_eq!(&parallel[24..], &[0; 12]);
    let _ = std::fs::remove_file(path);
}

fn block(logical: u64, on_disk: u64, comp: u32, kraken: bool) -> UBlock {
    UBlock {
        logical,
        on_disk,
        comp,
        uncomp: 16,
        kraken,
        even_comp: 0,
        flags: 0,
    }
}
