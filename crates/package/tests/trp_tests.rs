//! A trophy package's directory on a built fixture: the header checks, names, big-endian
//! offsets and sizes, and the refusals. The DUMPS folder titles' real files are opt-in
//! (`PSXRS_DUMP_PS4_TRP` names one `trophy00.trp`).

use package::formats::trp::{self, ENTRY_SIZE, HEADER_SIZE, TrpEntry};
use package::model::error::Reason;

const FILE: &str = "trophy00.trp";

fn header(count: u32, entry_size: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; HEADER_SIZE];
    bytes[..4].copy_from_slice(&trp::MAGIC);
    bytes[0x10..0x14].copy_from_slice(&count.to_be_bytes());
    bytes[0x14..0x18].copy_from_slice(&entry_size.to_be_bytes());
    bytes
}

fn entry(name: &str, offset: u64, size: u64) -> Vec<u8> {
    let mut bytes = vec![0u8; ENTRY_SIZE];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    bytes[32..40].copy_from_slice(&offset.to_be_bytes());
    bytes[40..48].copy_from_slice(&size.to_be_bytes());
    bytes
}

#[test]
fn the_directory_lists_names_offsets_and_sizes() {
    assert_eq!(trp::entry_count(FILE, &header(2, 0x40)), Ok(2));
    let mut directory = entry("ICON0.PNG", 0x100, 0x20);
    directory.extend(entry(&"N".repeat(32), 0x120, 0x10));
    let entries = trp::entries(FILE, &directory, 0x130).expect("parses");
    let expected = |name: &str, offset, size| TrpEntry {
        name: name.to_owned(),
        offset,
        size,
    };
    assert_eq!(
        entries,
        [
            expected("ICON0.PNG", 0x100, 0x20),
            expected(&"N".repeat(32), 0x120, 0x10)
        ]
    );
}

#[test]
fn a_bad_header_is_refused_by_field() {
    let short = trp::entry_count(FILE, &[0u8; 0x20]).expect_err("short");
    assert!(matches!(short.reason, Reason::Truncated));
    let mut wrong = header(1, 0x40);
    wrong[0] = 0;
    let error = trp::entry_count(FILE, &wrong).expect_err("magic");
    assert!(matches!(error.reason, Reason::BadMagic { .. }));
    assert_eq!(error.field, "trp magic");
    for bad in [header(1, 0x30), header(trp::MAX_ENTRIES + 1, 0x40)] {
        let error = trp::entry_count(FILE, &bad).expect_err("entries");
        assert!(matches!(error.reason, Reason::FieldOutOfRange));
    }
}

#[test]
fn an_entry_outside_the_file_or_a_torn_directory_is_refused() {
    let outside = trp::entries(FILE, &entry("TROP000.PNG", 0x100, 0x31), 0x130);
    let error = outside.expect_err("outside");
    assert_eq!(error.field, "TROP000.PNG");
    assert_eq!(error.offset, HEADER_SIZE as u64);
    assert!(matches!(error.reason, Reason::FieldOutOfRange));
    let wrapped = trp::entries(FILE, &entry("A", u64::MAX, 2), u64::MAX);
    assert!(wrapped.is_err());
    let torn = trp::entries(FILE, &[0u8; ENTRY_SIZE + 1], 0x1000).expect_err("torn");
    assert!(matches!(torn.reason, Reason::Truncated));
}

/// A real trophy package: the directory parses, every entry lies inside the file, and it holds
/// the game icon and a run of trophy icons from `TROP000.PNG`.
#[test]
fn a_real_trophy_package_lists_its_icons() {
    let Some(path) = std::env::var_os("PSXRS_DUMP_PS4_TRP").filter(|value| !value.is_empty())
    else {
        println!("skipped: set PSXRS_DUMP_PS4_TRP to a trophy00.trp");
        return;
    };
    let bytes = std::fs::read(&path).expect("reads");
    let count = trp::entry_count(FILE, &bytes).expect("header") as usize;
    let directory = &bytes[HEADER_SIZE..HEADER_SIZE + count * ENTRY_SIZE];
    let entries = trp::entries(FILE, directory, bytes.len() as u64).expect("directory");
    assert_eq!(entries.len(), count);
    let has = |name: &str| entries.iter().any(|entry| entry.name == name);
    assert!(has("ICON0.PNG") && has("TROP000.PNG"), "{entries:?}");
    let icon = entries.iter().find(|entry| entry.name == "ICON0.PNG");
    let icon = icon.expect("icon");
    let png = &bytes[icon.offset as usize..icon.offset as usize + 4];
    assert_eq!(png, [0x89, b'P', b'N', b'G'], "the icon is a plain PNG");
    println!("{count} entries");
}
