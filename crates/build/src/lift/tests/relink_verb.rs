//! Opt-in: the verb itself on a real build (`PSXRS_LIFT_PROBE`), and a read-only answer to
//! whether existing packages can be relinked (`PSXRS_RELINK_CHECK`: their folders, with `;`
//! between them). The second opens nothing for writing and starts only `clang --version`.

use std::path::Path;

use super::package::build;
use crate::constants::{play, relink as words};
use crate::lift::relink::{kept, read_manifest, record};
use crate::lift::{LiftError, runner, toolchain};

#[test]
fn the_verb_makes_this_program_the_host_with_and_without_a_player() {
    if !super::probe() {
        return;
    }
    let me = std::env::current_exe().expect("this program");
    let me = std::fs::read(me).expect("this program");
    let run = |arguments: &[&str]| {
        let arguments: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
        crate::cli::run(&arguments)
    };
    let game = build("verb", false, true, true);
    let outdir = game.root.display().to_string();
    let verb = ["relink", "--outdir", &outdir, "-o", "Game", "--machine"];
    assert_eq!(run(&verb), 0);
    let headless = game.data.join("psxrs-lift-run.exe");
    assert!(std::fs::read(&game.player).expect("player") == me);
    assert!(std::fs::read(&headless).expect("headless") == me);
    assert!(game.play().starts_with("DONE"));

    // a developer's package: the folder itself, and no player
    std::fs::write(&game.player, b"not part of it").expect("write");
    std::fs::write(&headless, b"an old host").expect("write");
    let data = game.data.display().to_string();
    assert_eq!(run(&["relink", "--outdir", &data]), 0);
    assert!(std::fs::read(&headless).expect("headless") == me);
    let player = std::fs::read(&game.player).expect("player");
    assert_eq!(player, b"not part of it");
}

fn check(package: &Path) -> Result<String, LiftError> {
    let identity = toolchain::identity(&toolchain::clang()?)?;
    let manifest = read_manifest(&package.join(play::MANIFEST))?;
    let parts = toolchain::kept_parts(package)?;
    let old = kept::read(&package.join(words::RUNNER_SOURCE))?;
    let values = record::values(&manifest, &String::from_utf8_lossy(&old));
    let (entry, addends) = values.ok_or(LiftError(words::RUNNER_UNREADABLE.to_owned()))?;
    let native = record::native(&manifest, &addends);
    let header = crate::lift::generate::package_header()?;
    let index = translator::HeaderIndex::new(&header).map_err(LiftError)?;
    let objects = kept::objects(package, &manifest, &native, &identity, &index)?;
    let same = runner::source(&native, entry)?.as_bytes() == old;
    Ok(format!(
        "can be relinked: {} objects, {} parts, recorded: {}, its runner.c is {} this program's",
        objects.len(),
        parts.len(),
        manifest.link.is_some(),
        if same { "the same as" } else { "not" }
    ))
}

#[test]
fn existing_packages_say_whether_they_can_be_relinked() {
    let Some(folders) = std::env::var_os("PSXRS_RELINK_CHECK") else {
        return;
    };
    for package in std::env::split_paths(&folders) {
        let start = std::time::Instant::now();
        let answer = check(&package).unwrap_or_else(|why| format!("needs a full build: {}", why.0));
        println!("{}: {answer} ({:?})", package.display(), start.elapsed());
    }
}
