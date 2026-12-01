//! The modules a title loads while it runs: found by their bytes, under any name and in any
//! folder but the ones with modules that are not the title's.
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use package::formats::module_header::is_module;
use package::open_executables;

const PARAM: &[u8] = br#"{"titleId":"PPSA00001","contentId":"UP0000-PPSA00001_00-0000000000000000","contentVersion":"01.000.000","localizedParameters":{"defaultLanguage":"en-US","en-US":{"titleName":"Fixture"}}}"#;
const MODULE: u16 = 0xfe18;
const PROGRAM: u16 = 0xfe10;

/// An ELF header of this type; `mark` tells the files apart.
fn elf(kind: u16, mark: u8) -> Vec<u8> {
    let mut bytes = vec![0; 0x40];
    bytes[..5].copy_from_slice(b"\x7fELF\x02");
    bytes[0x10..0x12].copy_from_slice(&kind.to_le_bytes());
    bytes[0x12..0x14].copy_from_slice(&0x3eu16.to_le_bytes());
    bytes[0x3f] = mark;
    bytes
}

/// A SELF with this many segment entries, then the ELF header.
fn wrapped(magic: [u8; 4], entries: u16, elf: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 0x20 + usize::from(entries) * 0x20];
    bytes[..4].copy_from_slice(&magic);
    bytes[0x18..0x1a].copy_from_slice(&entries.to_le_bytes());
    bytes.extend_from_slice(elf);
    bytes
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("psxrs-late-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = Self(root);
        folder.put("sce_sys/param.json", PARAM);
        folder.put("sce_sys/icon0.png", b"png");
        folder
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, bytes).expect("file");
    }
}

/// Each file's path, whether it is late, and its mark.
fn opened(root: &Path) -> Vec<(String, bool, u8)> {
    let files = open_executables(root).expect("opens").files;
    let each = files.into_iter();
    each.map(|file| (file.path, file.late, file.bytes[0x3f]))
        .collect()
}

#[test]
fn a_module_is_known_by_its_magic_machine_and_type() {
    let module = elf(MODULE, 0);
    assert_eq!(is_module(&module), Some(true));
    for magic in [
        package::constants::SELF_MAGIC_PS4,
        package::constants::SELF_MAGIC_PS5,
    ] {
        assert_eq!(is_module(&wrapped(magic, 8, &module)), Some(true));
        assert_eq!(is_module(&wrapped(magic, 8, &elf(PROGRAM, 0))), Some(false));
        assert_eq!(is_module(&wrapped(magic, 8, b"")), None, "cut short");
    }
    assert_eq!(is_module(&elf(PROGRAM, 0)), Some(false));
    let (mut arm, mut narrow) = (module.clone(), module.clone());
    arm[0x12] = 0xb7;
    narrow[4] = 1;
    assert_eq!(is_module(&arm), Some(false), "another machine");
    assert_eq!(is_module(&narrow), Some(false), "32-bit");
    assert_eq!(is_module(b"a text file"), Some(false));
    assert_eq!(is_module(b""), Some(false));
}

#[test]
fn late_modules_come_last_and_other_files_are_not_modules() {
    let folder = Folder::new("plain");
    folder.put("eboot.bin", &elf(PROGRAM, 1));
    folder.put("sce_module/libc.prx", &elf(MODULE, 2));
    folder.put("Media/Plugins/any.name", &elf(MODULE, 3));
    folder.put("Media/text.prx", b"a text file");
    folder.put("Media/empty.prx", b"");
    folder.put("other.self", &elf(PROGRAM, 4));
    // The console's own file in every title, and a repack's copy of a system library.
    folder.put("sce_sys/about/right.sprx", &elf(MODULE, 5));
    folder.put("fakelib/libSceAgc.sprx", &elf(MODULE, 6));
    assert_eq!(
        opened(&folder.0),
        [
            ("eboot.bin".to_owned(), false, 1),
            ("sce_module/libc.prx".to_owned(), false, 2),
            ("Media/Plugins/any.name".to_owned(), true, 3),
        ]
    );
}

#[test]
fn in_a_dump_the_source_folder_hides_app0() {
    let folder = Folder::new("dumped");
    folder.put("source/eboot.bin", &elf(PROGRAM, 1));
    folder.put("source/sce_module/libc.prx", &elf(MODULE, 2));
    folder.put("source/Media/both.prx", &elf(MODULE, 3));
    folder.put("source/Media/data.prx", b"no module");
    folder.put("app0/Media/both.prx", &elf(MODULE, 4));
    folder.put("app0/Media/data.prx", &elf(MODULE, 5));
    folder.put("app0/Media/only.prx", &elf(MODULE, 6));
    folder.put("app0/sce_module/libc.prx", &elf(MODULE, 7));
    assert_eq!(
        opened(&folder.0),
        [
            ("eboot.bin".to_owned(), false, 1),
            ("sce_module/libc.prx".to_owned(), false, 2),
            ("Media/both.prx".to_owned(), true, 3),
            ("Media/only.prx".to_owned(), true, 6),
        ]
    );
}

#[test]
fn a_header_past_the_bytes_read_is_an_error_and_not_a_guess() {
    let folder = Folder::new("long");
    folder.put("eboot.bin", &elf(PROGRAM, 1));
    let long = wrapped(package::constants::SELF_MAGIC_PS5, 0x200, &elf(MODULE, 2));
    folder.put("Media/long.prx", &long);
    let error = open_executables(&folder.0).expect_err("refused");
    let text = error.to_string();
    assert!(
        text.contains("Media/long.prx") && text.contains("SELF entry count"),
        "{text}"
    );
}
