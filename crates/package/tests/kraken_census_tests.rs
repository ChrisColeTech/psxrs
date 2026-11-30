//! Entropy census framing tests. Unsupported codecs are counted without being decoded.

use package::constants::kraken;
use package::formats::kraken::census::inspect_block;

fn short_array(codec: u8, body: &[u8], output_extra: usize) -> Vec<u8> {
    let src = body.len();
    let bits = ((0x80 | (usize::from(codec) << 4)) << 16) | (output_extra << 10) | src;
    let mut out = vec![(bits >> 16) as u8, (bits >> 8) as u8, bits as u8];
    out.extend_from_slice(body);
    out
}

#[test]
fn unsupported_entropy_types_are_counted_before_decode() {
    for codec in [1u8, 3, 6, 7] {
        let payload = short_array(codec, &[0], 1);
        let found = inspect_block(&payload, 0, 0, 2).expect("framing is valid");
        assert_eq!(found.arrays[codec as usize], 1);
        assert_eq!(found.total(), 1);
    }
}

#[test]
fn recursive_arrays_count_their_children() {
    let mut body = vec![2];
    body.extend_from_slice(&[0x80, 1, 9]);
    body.extend_from_slice(&[0x80, 2, 8, 7]);
    let payload = short_array(kraken::ENTROPY_RECURSIVE as u8, &body, 2);
    let found = inspect_block(&payload, 0, 0, payload.len() + 1).expect("recursive framing");
    assert_eq!(found.arrays[kraken::ENTROPY_RECURSIVE as usize], 1);
    assert_eq!(found.arrays[kraken::ENTROPY_RAW as usize], 2);
}

#[test]
fn malformed_or_trailing_arrays_are_rejected() {
    assert!(inspect_block(&[0x90, 4], 0, 0, 3).is_err());
    let mut payload = short_array(1, &[0], 1);
    payload.push(0);
    assert!(inspect_block(&payload, 0, 0, 2).is_err());
}

#[test]
fn stored_chunks_have_no_entropy_arrays() {
    let found = inspect_block(&[1, 2, 3], 0, 0, 3).expect("stored");
    assert_eq!(found.total(), 0);
}

#[test]
fn a_new_lz_chunk_census_counts_mixed_kinds_alongside_the_seed() {
    // One newLZ-framed chunk (flags = CHUNK0_NEW_LZ): eight seed bytes, the 0x80 excess
    // header, then the table's arrays in the order `inspect_chunk` walks: an RLE array, a
    // tANS array, the 0x80 offsets-scaling byte, a recursive array of two raw children, and
    // the trailing raw array.
    let mut chunk = vec![0u8; kraken::SEED_SIZE];
    chunk.push(0x80);
    chunk.extend(short_array(kraken::ENTROPY_RLE as u8, &[0, 1, 2, 3], 1));
    chunk.extend(short_array(kraken::ENTROPY_TANS as u8, &[4, 5, 6, 7], 1));
    chunk.push(0x80);
    let mut recursive_body = vec![2u8, 0x80, 0x02, 0x11, 0x22];
    recursive_body.extend([0x80, 0x03, 0x33, 0x44, 0x55]);
    chunk.extend(short_array(
        kraken::ENTROPY_RECURSIVE as u8,
        &recursive_body,
        1,
    ));
    chunk.extend([0x80, 0x02, 0xAA, 0xBB]);
    let found = inspect_block(&chunk, kraken::CHUNK0_NEW_LZ, 0, 64).expect("the chunk frames");
    assert_eq!(found.arrays[kraken::ENTROPY_RLE as usize], 1);
    assert_eq!(found.arrays[kraken::ENTROPY_TANS as usize], 1);
    assert_eq!(found.arrays[kraken::ENTROPY_RECURSIVE as usize], 1);
    assert_eq!(found.arrays[kraken::ENTROPY_RAW as usize], 3);
    assert_eq!(found.total(), 6);
}

#[test]
fn a_block_census_names_the_files_its_kinds_land_in() {
    use package::formats::kraken::census::EntropyCensus;
    use package::formats::kraken::census_files::assign;
    use package::model::inner::InnerFile;
    use package::model::naps::UBlock;

    let files = vec![
        InnerFile {
            path: "data/a.rpf".to_string(),
            logical: 0,
            size: 0x4_0000,
        },
        InnerFile {
            path: "data/b.rpf".to_string(),
            logical: 0x4_0000,
            size: 0x2_0000,
        },
        InnerFile {
            path: "sparse.bin".to_string(),
            logical: 0x6_0000,
            size: 0x4_0000,
        },
    ];
    let blocks = vec![
        UBlock {
            logical: 0,
            on_disk: 0,
            comp: 0x4_0000,
            uncomp: 0x4_0000,
            kraken: true,
            even_comp: 0,
            flags: kraken::CHUNK0_NEW_LZ,
        },
        UBlock {
            logical: 0x4_0000,
            on_disk: 0x1000,
            comp: 0x1_0000,
            uncomp: 0x2_0000,
            kraken: true,
            even_comp: 0,
            flags: 0,
        },
    ];
    let mut tans_only = EntropyCensus::default();
    tans_only.arrays[kraken::ENTROPY_TANS as usize] = 1;
    let mut rle_only = EntropyCensus::default();
    rle_only.arrays[kraken::ENTROPY_RLE as usize] = 2;
    let found = vec![tans_only, rle_only];
    let per_file = assign(&files, &blocks, &found);
    assert_eq!(per_file[0].path, "data/a.rpf");
    assert_eq!(per_file[0].entropy.arrays[kraken::ENTROPY_TANS as usize], 1);
    assert_eq!(per_file[0].entropy.total(), 1);
    assert_eq!(per_file[1].path, "data/b.rpf");
    assert_eq!(per_file[1].entropy.arrays[kraken::ENTROPY_RLE as usize], 2);
    assert_eq!(per_file[2].path, "sparse.bin");
    assert_eq!(per_file[2].entropy.total(), 0);
}
