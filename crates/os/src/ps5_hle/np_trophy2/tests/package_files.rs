//! The trophy package: trophies, groups and texts read (the default language when the
//! console's is missing); opt-in (`PSXRS_DUMP_PS5`, a PS5 dump folder) the title's own.

use super::super::package::{BASE_GROUP, parse_package};
use super::{CONF, META, container};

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
    let fields = (first.grade, first.hidden, first.group);
    assert_eq!(fields, (4, true, BASE_GROUP));
    assert_eq!(
        (first.name.as_str(), first.detail.as_str()),
        ("First", "Do it.")
    );
    let tenth = &package.trophies[&2];
    assert_eq!((tenth.grade, tenth.group, tenth.target), (2, 1, Some(10)));
    assert_eq!(tenth.reward_name, "A hat");
    let textless = parse_package(&container(&files[..1]), "en-US");
    assert!(textless.is_none(), "no texts");
    assert!(parse_package(b"not a package", "en-US").is_none());
}

#[test]
fn the_dumps_own_package_when_asked() {
    let Some(dump) = std::env::var_os("PSXRS_DUMP_PS5") else {
        println!("skipped: set PSXRS_DUMP_PS5 to a PS5 dump folder");
        return;
    };
    let path = std::path::Path::new(&dump).join("sce_sys/trophy2/trophy00.ucp");
    let Ok(bytes) = std::fs::read(&path) else {
        println!("skipped: {} has no trophy package", path.display());
        return;
    };
    let package = parse_package(&bytes, "en-US").expect("the title's package parses");
    assert!(!package.trophies.is_empty() && !package.title.is_empty());
    let platinum = package.trophies.values().filter(|t| t.grade == 1).count();
    assert_eq!(platinum, 1);
}
