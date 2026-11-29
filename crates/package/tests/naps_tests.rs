//! Synthetic NAPS fixtures (docs/00 §5): the packed header counts, the CblockInfo bit
//! unpacking, and the two candidate placements of the table — the fitting one is kept, and a
//! placement that fails structurally is dropped. Geometry: header 16, outer digests 8 bytes
//! each, shuffle patterns 8 bytes each, then the file-offset table.

use psxrs_package::constants::naps;
use psxrs_package::formats::naps::Layout;
use psxrs_package::formats::naps_cblock::decode_cblock;
use psxrs_package::model::naps::FileOffset;

fn header(
    files: u64,
    compression: u64,
    shuffle: u64,
    ublocks: u64,
    outer: u64,
    cblocks: u64,
) -> [u8; 16] {
    let w0 = (files - 1) | (compression << 24) | (shuffle << 28) | (ublocks << 32);
    let w1 = outer | ((cblocks - 2) << 24);
    let mut h = [0u8; 16];
    h[0..8].copy_from_slice(&w0.to_le_bytes());
    h[8..16].copy_from_slice(&w1.to_le_bytes());
    h
}

fn data_record(offset_mod: u32, clen_minus1: u32) -> [u8; 9] {
    // kde predictor 0 and shuffle index 0: both stay clear of the packed bits.
    let lo = u64::from(offset_mod) | (u64::from(clen_minus1) << 38);
    let mut raw = [0u8; 9];
    raw[0..8].copy_from_slice(&lo.to_le_bytes());
    raw
}

fn run_base(start_256k: u32, offset_mod: u32) -> [u8; 9] {
    let lo = u64::from(offset_mod) | (1 << 18) | (u64::from(start_256k & 0x7FFF) << 49);
    let hi = ((start_256k >> 15) & 0x1FF) as u8;
    let mut raw = [0u8; 9];
    raw[0..8].copy_from_slice(&lo.to_le_bytes());
    raw[8] = hi;
    raw
}

fn write_file_offset(blob: &mut [u8], at: usize, offset: u64, kind: u8) {
    for shift in 0..5 {
        blob[at + shift] = (offset >> (8 * shift)) as u8;
    }
    blob[at + 5] = kind;
}

/// files 3, ublocks 2, outer blocks 5, three CblockInfo rows at 88 (the unpadded placement).
fn naps_fixture() -> Vec<u8> {
    let mut blob = vec![0u8; 115];
    blob[0..16].copy_from_slice(&header(3, 2, 0, 2, 5, 3));
    write_file_offset(&mut blob, 56, 0, 0);
    write_file_offset(&mut blob, 62, 0x30000, 0);
    write_file_offset(&mut blob, 68, 0x50000, naps::KIND_MOUNT);
    for (index, raw) in [
        data_record(0, 0x2FFFF),
        data_record(0x30000, 0x1FFFF),
        data_record(0x10000, 0),
    ]
    .into_iter()
    .enumerate()
    {
        blob[88 + index * 9..88 + (index + 1) * 9].copy_from_slice(&raw);
    }
    blob
}

#[test]
fn header_counts_unpack() {
    let counts = Layout::parse(&naps_fixture()).expect("parses").counts;
    assert_eq!(counts.files, 3);
    assert_eq!(counts.compression_type, 2);
    assert_eq!(counts.ublocks, 2);
    assert_eq!(counts.outer_blocks, 5);
    assert_eq!(counts.cblock_infos, 3);
    assert_eq!(counts.u2c_count(), 1);
}

#[test]
fn the_fitting_placement_is_kept_and_the_short_one_dropped() {
    let layout = Layout::parse(&naps_fixture()).expect("parses");
    let starts: Vec<usize> = layout.candidates.iter().map(|c| c.start).collect();
    assert_eq!(
        starts,
        vec![88],
        "the unpadded placement wins; got {starts:?}"
    );
    assert_eq!(layout.mount_size(), 0x50000);
    let sorted: Vec<u64> = layout.file_offsets.iter().map(|f| f.offset).collect();
    assert_eq!(sorted, vec![0, 0x30000, 0x50000]);
    assert_eq!(layout.next_boundary(0, 0x50000), 0x30000);
    assert_eq!(layout.next_boundary(0x30000, 0x50000), 0x50000);
    let first = layout.first_at_or_after(0x30000);
    assert_eq!(
        first,
        Some(FileOffset {
            kind: 0,
            offset: 0x30000
        })
    );
}

#[test]
fn a_layout_without_a_valid_table_is_refused() {
    let mut blob = naps_fixture();
    blob.resize(90, 0); // cuts every placement short
    assert!(Layout::parse(&blob).is_err());
}

#[test]
fn cblock_records_decode_both_kinds() {
    let data = decode_cblock(&data_record(0x12345, 0x1ABCD));
    assert!(!data.is_run_base);
    assert_eq!(data.offset_mod, 0x12345);
    assert_eq!(data.even_comp(), 0x1ABCD + 1);
    assert_eq!(data.kraken_flags(), 0);
    assert!(!data.kraken());
    let mut raw = data_record(0, 0);
    let mut lo = [0u8; 8];
    lo.copy_from_slice(&raw[0..8]);
    let packed = u64::from_le_bytes(lo) | (2 << 56) | (3 << 59);
    raw[0..8].copy_from_slice(&packed.to_le_bytes());
    let with_kde = decode_cblock(&raw);
    assert!(with_kde.kraken());
    assert_eq!(with_kde.kraken_flags(), 0x32);
}

/// files 1, ublocks 0, outer blocks 1: the mount entry covers the whole image; both placements
/// (40 and 48) hold a run base — the 40 window's data record is the 48 window's run base.
fn run_base_fixture(start_256k: u32, offset_mod: u32) -> Vec<u8> {
    let mut blob = vec![0u8; 66];
    blob[0..16].copy_from_slice(&header(1, 2, 0, 0, 1, 2));
    write_file_offset(&mut blob, 24, 0x10000, naps::KIND_MOUNT);
    blob[40..49].copy_from_slice(&run_base(start_256k, offset_mod));
    blob[48..57].copy_from_slice(&run_base(start_256k, offset_mod));
    blob[57..66].copy_from_slice(&data_record(0x100, 0));
    blob
}

#[test]
fn a_run_base_needs_a_data_record_inside_the_image() {
    // Run start 512 doubles to the 256 KiB block 256: far past the 0x10000-byte image, at both
    // placements — so the whole layout is refused.
    assert!(Layout::parse(&run_base_fixture(512, 0)).is_err());
    // Run start 1 with the data record 0x100 bytes in lands inside the image. Both windows
    // parse; the unshifted one (start 48) holds the aligned run base and data record.
    let layout = Layout::parse(&run_base_fixture(1, 0x100)).expect("parses");
    let aligned = layout
        .candidates
        .iter()
        .find(|c| c.start == 48)
        .expect("the aligned placement parses");
    assert_eq!(
        aligned.cblocks[0].run_on_disk(&aligned.cblocks[1]),
        0x100,
        "run start block 1's low half is block 0, 0x100 bytes in"
    );
}
