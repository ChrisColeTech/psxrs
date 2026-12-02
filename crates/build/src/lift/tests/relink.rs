//! Opt-in (`PSXRS_LIFT_PROBE`: the real compiler and linker): a real build takes a new host and
//! a new runner, keeps its objects, and is left as it was by every refusal and failure.

#[cfg(windows)]
#[path = "relink_in_use.rs"]
mod in_use;
#[path = "relink_package.rs"]
mod package;
#[path = "relink_protocol.rs"]
mod protocol;
#[path = "relink_verb.rs"]
mod verb;

use std::path::{Path, PathBuf};

use package::{Files, HALTED, Package, build, files};

use super::{LinkRecord, record};
use crate::constants::relink as words;
use crate::lift::publish;

fn probe() -> bool {
    std::env::var_os("PSXRS_LIFT_PROBE").is_some()
}

/// The files that differ, by name.
fn changed(before: &Files, after: &Files) -> Vec<String> {
    let paths = before.keys().chain(after.keys());
    let differs = paths.filter(|path| before.get(*path) != after.get(*path));
    let names = differs.filter_map(|path| path.file_name());
    let mut names: Vec<_> = names.map(|n| n.to_string_lossy().into_owned()).collect();
    names.sort();
    names.dedup();
    names
}

const HOSTS: [&str; 3] = ["Game.exe", "manifest.json", "psxrs-lift-run.exe"];
const ALL: [&str; 5] = [
    "Game.exe",
    "lift-image.exe",
    "manifest.json",
    "psxrs-lift-run.exe",
    "runner.c",
];

#[test]
fn a_new_host_alone_is_copied_and_nothing_is_linked() {
    if !probe() {
        return;
    }
    let game = build("host", false, false, true);
    let before = files(&game.root);
    let start = std::time::Instant::now();
    assert_eq!(game.relink(), Ok(None));
    println!("host only, nothing linked: {:?}", start.elapsed());
    assert_eq!(changed(&before, &files(&game.root)), HOSTS);
    for host in [&game.player, &game.data.join("psxrs-lift-run.exe")] {
        assert_eq!(std::fs::read(host).expect("host"), b"the next host");
    }
    assert!(game.play().starts_with("DONE"));
}

#[test]
fn a_new_runner_is_linked_with_the_kept_objects() {
    if !probe() {
        return;
    }
    for (name, split) in [("one", false), ("parts", true)] {
        let game = build(name, split, true, true);
        let checks = || {
            let runner = std::fs::read_to_string(game.data.join("runner.c")).expect("runner");
            (runner.contains(HALTED), game.manifest().link)
        };
        assert!(game.play().starts_with("OLD"));
        let (old, record) = checks();
        assert!(!old, "a halted function has a result until the relink");
        let before = files(&game.root);
        let start = std::time::Instant::now();
        assert_eq!(game.relink(), Ok(Some(3)));
        let (new, relinked) = checks();
        assert!(new, "and none after it");
        let versions = |link: Option<LinkRecord>| link.map(|link| (link.protocol, link.code));
        assert_eq!(versions(record), versions(relinked));
        println!("{name}: runner compiled and linked: {:?}", start.elapsed());
        // so neither the objects, the generated code, nor a part is written again
        assert_eq!(changed(&before, &files(&game.root)), ALL);
        assert!(game.play().starts_with("DONE"));
        assert_eq!(game.relink(), Ok(None), "the image holds this runner now");
        assert!(game.play().starts_with("DONE"));
    }
}

/// A build from before the record has code version 1, so it needs a full build, by name. Its
/// entry point and addends can still be read from its `runner.c`.
#[test]
fn a_build_without_a_record_is_refused() {
    if !probe() {
        return;
    }
    let game = build("unrecorded", false, true, false);
    let before = files(&game.root);
    let error = game.relink_with(None).expect_err("an older build");
    let says = |text| error.contains(text);
    assert!(says(words::CODE_CHANGED) && says(words::FULL), "{error}");
    assert_eq!(changed(&before, &files(&game.root)), [""; 0]);
    let runner = std::fs::read_to_string(game.data.join("runner.c")).expect("runner");
    assert!(runner.contains("{0x1000ull,0x7fff000000000000ull,-16ll,\"NID\"},"));
    let values = record::values(&game.manifest(), &runner);
    assert_eq!(values, Some((0x40_0000, vec![-16])));
    assert!(game.play().starts_with("OLD"));
}

/// An image the manifest does not name is never kept.
#[test]
fn an_image_that_is_not_the_builds_is_linked_again() {
    if !probe() {
        return;
    }
    let game = build("foreign", false, false, true);
    std::fs::write(game.data.join("lift-image.exe"), b"another image").expect("write");
    assert_eq!(game.relink(), Ok(Some(3)));
    assert!(game.play().starts_with("DONE"));
}

/// A failure after the first files are in place: the player's folder does not exist.
#[test]
fn a_failure_part_way_leaves_the_old_build_working() {
    if !probe() {
        return;
    }
    let game = build("rollback", false, true, true);
    let before = files(&game.root);
    let player = game.root.join("gone/Game.exe");
    let error = game.relink_with(Some(&player)).expect_err("no such folder");
    assert!(
        error.contains(&player.display().to_string()) && !error.contains(words::FULL),
        "{error}"
    );
    assert_eq!(changed(&before, &files(&game.root)), [""; 0]);
    assert_eq!(std::fs::read_dir(&game.root).expect("list").count(), 5);
    assert!(game.play().starts_with("OLD"));
}

#[test]
fn every_refusal_says_why_and_changes_nothing() {
    if !probe() {
        return;
    }
    type Change = fn(&Package);
    let cases: [(&str, bool, &str, Change); 10] = [
        ("header", false, words::HEADER_CHANGED, |game| {
            edit(&game.data.join("psxrs_cpu.h"), |text| format!("//\n{text}"));
        }),
        ("damaged", false, words::HEADER_DAMAGED, |game| {
            edit(&game.data.join("psxrs_cpu.h"), |text| format!("{text}//\n"));
        }),
        ("source", false, words::OBJECT_GONE, |game| {
            edit(&game.data.join("generated/chunk_00001.c"), |text| {
                format!("{text}//\n")
            });
        }),
        ("object", false, words::OBJECT_GONE, |game| {
            let mut objects = std::fs::read_dir(game.data.join("objects")).expect("objects");
            let object = objects.next().expect("an object").expect("entry").path();
            std::fs::remove_file(object).expect("remove");
        }),
        ("table", false, words::TABLE_CHANGED, |game| {
            edit(&game.data.join("generated/functions.c"), |text| {
                text.replace("lx_trace_dispatch(c);switch", "switch")
            });
        }),
        ("code", false, words::CODE_CHANGED, |game| {
            record(game, |link| link.code += 1);
        }),
        // from before every call was checked (W-LIFT7)
        ("unchecked", true, words::CODE_CHANGED, |game| {
            record(game, |link| link.code = 1);
        }),
        ("runner", false, words::RUNNER_UNREADABLE, |game| {
            let mut manifest = game.manifest();
            manifest.link = None;
            publish::write_manifest(&game.data, &manifest).expect("manifest");
            edit(&game.data.join("runner.c"), |text| {
                text.replace("-16ll,\"NID\"", "-16ll,\"DIN\"")
            });
        }),
        ("core", true, words::PARTS_CHANGED, |game| {
            edit(&game.data.join("lift-core.def"), |text| {
                text.replace("lx_dispatch\n", "")
            });
        }),
        ("part", true, "lift-part-01.dll is missing", |game| {
            std::fs::remove_file(game.data.join("lift-part-01.dll")).expect("remove");
        }),
    ];
    for (name, split, reason, change) in cases {
        let game = build(name, split, true, true);
        change(&game);
        let before = files(&game.root);
        let error = game.relink().expect_err(name);
        println!("{name}: {error}");
        assert!(error.starts_with("Cannot relink Game: "), "{error}");
        assert!(
            error.contains(reason) && error.contains(words::FULL),
            "{error}"
        );
        assert_eq!(changed(&before, &files(&game.root)), [""; 0], "{name}");
    }
}

fn edit(path: &Path, change: impl Fn(String) -> String) {
    let text = std::fs::read_to_string(path).expect("read");
    let new = change(text.clone());
    assert_ne!(text, new, "{}", path.display());
    std::fs::write(path, new).expect("write");
}

fn record(game: &Package, change: impl Fn(&mut LinkRecord)) {
    let mut manifest = game.manifest();
    change(manifest.link.as_mut().expect("a record"));
    publish::write_manifest(&game.data, &manifest).expect("manifest");
}

/// Another compiler, flags or runner is another image.
#[test]
fn the_image_key_covers_the_compiler_and_the_runner() {
    let key = record::image_key("clang 21", b"runner");
    assert_eq!(key, record::image_key("clang 21", b"runner"));
    assert_ne!(key, record::image_key("clang 22", b"runner"));
    assert_ne!(key, record::image_key("clang 21", b"runner "));
}

/// A native build is refused by name. This needs no compiler.
#[test]
fn a_native_build_is_refused() {
    let root = std::env::temp_dir().join(format!("psxrs-relink-native-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    let manifest: PathBuf = root.join("manifest.json");
    std::fs::write(&manifest, r#"{"backend":"native"}"#).expect("manifest");
    let request = super::Request {
        name: "Game",
        package: &root,
        player: None,
        host: &manifest,
    };
    let error = super::run(&request).expect_err("native").0;
    assert!(error.contains(words::NATIVE), "{error}");
    std::fs::remove_dir_all(root).expect("remove");
}
