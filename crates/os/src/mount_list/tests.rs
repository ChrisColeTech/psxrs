use super::{BLOCK, Listing, image, of_paths};

/// A package's directories are the prefixes of its files; a listing's image is records
/// padded to four bytes, the last one running to the 512-byte boundary.
#[test]
fn paths_list_their_children_and_a_listing_is_a_record_image() {
    let paths = ["eboot.bin", "data/a.bin", "data/sub/b.bin", "data2/c"];
    let root = of_paths(paths.iter().copied(), "").expect("root");
    let named = |name: &str, directory: bool| (name.to_owned(), directory);
    let expected = [
        named("data", true),
        named("data2", true),
        named("eboot.bin", false),
    ];
    assert_eq!(root, expected);
    let data = of_paths(paths.iter().copied(), "data").expect("data");
    assert_eq!(data, [named("a.bin", false), named("sub", true)]);
    assert_eq!(
        of_paths(paths.iter().copied(), "dat"),
        None,
        "a prefix of a name"
    );
    assert_eq!(of_paths(std::iter::empty(), ""), Some(Vec::new()));

    let bytes = image(&data).expect("image");
    assert_eq!(bytes.len(), 0x200);
    assert_eq!(
        bytes[..16],
        [
            1, 0, 0, 0, 16, 0, 8, 5, b'a', b'.', b'b', b'i', b'n', 0, 0, 0
        ]
    );
    assert_eq!(bytes[16..20], [2, 0, 0, 0]);
    assert_eq!(
        u16::from_le_bytes([bytes[20], bytes[21]]),
        0x200 - 16,
        "to the boundary"
    );
    assert_eq!(bytes[22..28], [4, 3, b's', b'u', b'b', 0]);
    assert!(image(&Vec::new()).expect("empty").is_empty());
    assert!(image(&vec![("n".repeat(256), false)]).is_err());
}

/// The offset and length of each record.
fn records(bytes: &[u8]) -> Vec<(usize, usize)> {
    let (mut at, mut found) = (0, Vec::new());
    while at < bytes.len() {
        let length = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
        assert!(length >= 12, "a record of {length} bytes at {at}");
        found.push((at, length));
        at += length;
    }
    assert_eq!(at, bytes.len());
    found
}

fn lengths(names: &[usize]) -> Listing {
    let name = |length: &usize| ("n".repeat(*length), false);
    names.iter().map(name).collect()
}

/// A record of a name of 3 bytes is 12, of 7 is 16, and so on: 8, the name and a terminator,
/// padded to four. The first names leave `left` bytes of the block for the last one.
#[test]
fn a_record_that_ends_at_the_block_stays_and_one_that_passes_it_moves() {
    // 264 + 236 bytes: 12 are left, for a name of up to 3 bytes.
    let filled = [255, 227];
    for (name, places) in [
        (3, vec![(0, 264), (264, 236), (500, 12)]),
        (4, vec![(0, 264), (264, 248), (512, 512)]),
        (255, vec![(0, 264), (264, 248), (512, 512)]),
    ] {
        let mut names = filled.to_vec();
        names.push(name);
        let bytes = image(&lengths(&names)).expect("image");
        assert_eq!(records(&bytes), places, "a name of {name} bytes");
        assert_eq!(bytes.len() % BLOCK, 0);
    }
    // After a block that is exactly full, the next record starts the next block.
    let bytes = image(&lengths(&[255, 227, 3, 3])).expect("image");
    let expected = [(0, 264), (264, 236), (500, 12), (512, 512)];
    assert_eq!(records(&bytes), expected);
}

/// Each length of name, at each place in a block it can start at: no record passes its block.
#[test]
fn no_record_crosses_a_block_whatever_its_name() {
    for name in 1..=255 {
        for before in 0..40 {
            let mut names = vec![3; before];
            names.extend([name; 5]);
            let bytes = image(&lengths(&names)).expect("image");
            let found = records(&bytes);
            assert_eq!(found.len(), names.len());
            for (at, length) in found {
                assert!(at / BLOCK == (at + length - 1) / BLOCK, "{name} at {at}");
            }
        }
    }
}
