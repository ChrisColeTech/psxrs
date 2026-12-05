#![allow(clippy::expect_used, clippy::unwrap_used)]

//! libSceNpTrophy2 over a trophy package written in a folder: the package read, contexts and
//! their checks, registration, the game and trophy records; opt-in (`PSXRS_DUMP_PS5`, a PS5
//! dump folder) the title's own package.

use std::sync::{Arc, Mutex};

use super::package::{BASE_GROUP, parse_package};
use super::{State, Trophies};
use crate::{Args, RegistryError, Vfs};

const CONF: &str = r#"{"defaultLanguage":"en-US","trophies":[
    {"id":"0000","grade":"P","hidden":false},
    {"id":"0001","grade":"B","hidden":true,"platinumTrophyId":"0000"},
    {"id":2,"grade":"G","hasReward":true,"groupId":"001","unlockCondition":
        {"udsStatId":"7","comparator":"ge","targetValue":"10","progressive":true}}]}"#;
const META: &str = r#"{"metadata":{"titleMetadata":{"name":"Test Game"},
    "groupMetadata":[{"id":"001","name":"Extra"}],
    "trophyMetadata":[{"id":"0001","name":"First","detail":"Do it."},
        {"id":"0002","name":"Tenth","detail":"Ten times.","reward":"A hat"}]}}"#;

/// A container of `files` as the console lays it out (big-endian, 0x40-byte entries).
fn container(files: &[(&str, &[u8])]) -> Vec<u8> {
    let table = 0x40usize;
    let mut bytes = vec![0; table + 0x20 + files.len() * 0x40];
    bytes[..4].copy_from_slice(&0xb228_c60au32.to_be_bytes());
    bytes[4..8].copy_from_slice(&1u32.to_be_bytes());
    bytes[0x10..0x14].copy_from_slice(&(files.len() as u32).to_be_bytes());
    bytes[0x14..0x18].copy_from_slice(&(table as u32).to_be_bytes());
    for (index, (name, data)) in files.iter().enumerate() {
        let at = table + 0x20 + index * 0x40;
        bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
        let offset = bytes.len() as u64;
        bytes[at + 0x20..at + 0x28].copy_from_slice(&offset.to_be_bytes());
        bytes[at + 0x28..at + 0x30].copy_from_slice(&(data.len() as u64).to_be_bytes());
        bytes.extend_from_slice(data);
    }
    let size = bytes.len() as u64;
    bytes[8..16].copy_from_slice(&size.to_be_bytes());
    bytes
}

#[test]
fn a_package_reads_its_trophies_groups_and_texts() {
    let files = [
        ("tropconf.json", CONF.as_bytes()),
        ("tropmeta_en-US.json", META.as_bytes()),
    ];
    let package = parse_package(&container(&files), "fr-FR").expect("the default language");
    assert_eq!(package.title, "Test Game");
    assert_eq!(package.groups.get(&BASE_GROUP).unwrap(), "Test Game");
    assert_eq!(package.groups.get(&1).unwrap(), "Extra");
    assert_eq!(package.trophies.len(), 3);
    let first = &package.trophies[&1];
    assert_eq!(
        (first.grade, first.hidden, first.group),
        (4, true, BASE_GROUP)
    );
    assert_eq!(
        (first.name.as_str(), first.detail.as_str()),
        ("First", "Do it.")
    );
    let tenth = &package.trophies[&2];
    assert_eq!((tenth.grade, tenth.group, tenth.target), (2, 1, Some(10)));
    assert_eq!(tenth.reward_name, "A hat");
    assert!(
        parse_package(&container(&files[..1]), "en-US").is_none(),
        "no texts"
    );
    assert!(parse_package(b"not a package", "en-US").is_none());
}

struct Guest {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.memory.lock().unwrap();
        let bytes = memory.get(address as usize..address as usize + out.len());
        out.copy_from_slice(bytes.ok_or_else(|| RegistryError::new("t", "read", ""))?);
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.memory.lock().unwrap();
        let place = memory.get_mut(address as usize..address as usize + bytes.len());
        place
            .ok_or_else(|| RegistryError::new("t", "write", ""))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

fn service(tag: &str, with_package: bool) -> Trophies {
    let app0 = std::env::temp_dir().join(format!("psxrs-trophy2-{tag}-{}", std::process::id()));
    let folder = app0.join("sce_sys/trophy2");
    std::fs::create_dir_all(&folder).unwrap();
    let files = [
        ("tropconf.json", CONF.as_bytes()),
        ("tropmeta_en-US.json", META.as_bytes()),
    ];
    let path = folder.join("trophy00.ucp");
    if with_package {
        std::fs::write(&path, container(&files)).unwrap();
    } else {
        let _ = std::fs::remove_file(&path);
    }
    Trophies {
        vfs: Vfs::new(app0),
        state: Mutex::new(State::default()),
    }
}

const OUT: u64 = 0x10;
const DETAILS: u64 = 0x100;
const DATA: u64 = 0x800;

#[test]
fn contexts_register_and_answer_for_the_package() {
    let trophies = service("calls", true);
    let memory = Arc::new(Mutex::new(vec![0u8; 0x1000]));
    let call = |function: super::Call, integers: &[u64]| {
        let guest = Guest {
            integers: integers.to_vec(),
            memory: Arc::clone(&memory),
        };
        function(&trophies, &guest).expect("no stop")
    };
    let word = |at: u64| {
        let memory = memory.lock().unwrap();
        u32::from_le_bytes(memory[at as usize..at as usize + 4].try_into().unwrap())
    };
    assert_eq!(
        call(Trophies::create_context, &[0, 1, 0, 0]),
        0x8055_3904,
        "no out"
    );
    assert_eq!(
        call(Trophies::create_context, &[OUT, 1, 0, 1]),
        0x8055_3904,
        "options"
    );
    assert_eq!(call(Trophies::create_context, &[OUT, 1, 0, 0]), 0);
    assert_eq!(word(OUT), 1);
    assert_eq!(
        call(Trophies::create_context, &[OUT, 1, 0, 0]),
        0x8055_3910,
        "again"
    );
    assert_eq!(call(Trophies::create_handle, &[OUT]), 0);
    assert_eq!(word(OUT), 1);
    assert_eq!(
        call(Trophies::game_info, &[1, 1, DETAILS, 0]),
        0x8055_3920,
        "unregistered"
    );
    assert_eq!(call(Trophies::register_context, &[1, 1, 0]), 0);
    assert_eq!(call(Trophies::register_context, &[1, 1, 0]), 0x8055_3921);
    assert_eq!(
        call(Trophies::game_info, &[1, 1, 0, 0]),
        0x8055_3904,
        "nowhere to write"
    );
    assert_eq!(call(Trophies::game_info, &[1, 1, DETAILS, DATA]), 0);
    let counts: Vec<u32> = (0..6).map(|index| word(DETAILS + 4 * index)).collect();
    assert_eq!(counts, [2, 3, 1, 1, 0, 1], "groups, trophies, then P G S B");
    assert_eq!(&memory.lock().unwrap()[0x118..0x122], b"Test Game\0");
    assert!(
        (0..6).all(|index| word(DATA + 4 * index) == 0),
        "nothing earned"
    );
    assert_eq!(
        call(Trophies::trophy_info, &[1, 1, 9, DETAILS, DATA]),
        0x8055_390a
    );
    assert_eq!(call(Trophies::trophy_info, &[1, 1, 2, DETAILS, DATA]), 0);
    let fields: Vec<u32> = (0..5).map(|index| word(DETAILS + 4 * index)).collect();
    assert_eq!(
        fields,
        [2, 2, 1, 0x100, 1],
        "id, gold, group 1, reward flag, progress"
    );
    assert_eq!(word(DETAILS + 24), 10, "the target");
    assert_eq!(&memory.lock().unwrap()[0x120..0x126], b"Tenth\0");
    assert_eq!((word(DATA), word(DATA + 4), word(DATA + 8)), (2, 0, 1));
    assert_eq!(call(Trophies::handle_done, &[1]), 0);
    assert_eq!(call(Trophies::destroy_context, &[1]), 0);
    assert_eq!(call(Trophies::destroy_context, &[1]), 0x8055_3909);
    assert_eq!(call(Trophies::register_context, &[1, 1, 0]), 0x8055_3909);
}

#[test]
fn a_title_without_a_package_is_not_installed() {
    let trophies = service("none", false);
    let memory = Arc::new(Mutex::new(vec![0u8; 0x100]));
    let guest = |integers: &[u64]| Guest {
        integers: integers.to_vec(),
        memory: Arc::clone(&memory),
    };
    assert_eq!(
        Trophies::create_context(&trophies, &guest(&[OUT, 1, 0, 0])),
        Ok(0)
    );
    assert_eq!(
        Trophies::register_context(&trophies, &guest(&[1, 1, 0])),
        Ok(0x8055_391e)
    );
}

#[test]
fn the_dumps_own_package_when_asked() {
    let Some(dump) = std::env::var_os("PSXRS_DUMP_PS5") else {
        return;
    };
    let path = std::path::Path::new(&dump).join("sce_sys/trophy2/trophy00.ucp");
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let package = parse_package(&bytes, "en-US").expect("the title's package parses");
    assert!(!package.trophies.is_empty() && !package.title.is_empty());
    assert_eq!(
        package.trophies.values().filter(|t| t.grade == 1).count(),
        1
    );
}
