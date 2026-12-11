//! A test run's folder: which are taken, which are refused, and what is kept in one. No window.
#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};

use front::{Shared, TestRun};

/// A new folder of this test's own, removed when it ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let name = format!("psxrs-test-run-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch");
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(folder: &Path) -> Result<TestRun, String> {
    TestRun::open(folder, true, Shared::default())
}

fn refusal(result: Result<TestRun, String>) -> String {
    let error = result.err().expect("refused");
    assert!(error.starts_with("test run refused: "), "{error}");
    error
}

#[test]
fn a_missing_or_relative_folder_is_refused() {
    for folder in ["", "runs", "./runs", "\\runs"] {
        let error = refusal(open(Path::new(folder)));
        assert!(error.contains("must be a full path"), "{error}");
    }
}

#[test]
fn a_new_or_empty_folder_is_taken_and_can_be_used_again() {
    let scratch = Scratch::new("new");
    let folder = scratch.join("a").join("b");
    drop(open(&folder).expect("new"));
    assert!(folder.join("psxrs-test-run.txt").is_file());
    std::fs::write(folder.join("run.log"), "an earlier run").expect("log");
    drop(open(&folder).expect("again"));
    let empty = scratch.join("empty");
    std::fs::create_dir(&empty).expect("empty");
    open(&empty).expect("empty");
}

/// Somebody else's folder: a build folder with the owner's settings, say. Nothing changes in it.
#[test]
fn a_folder_with_other_files_is_refused_and_unchanged() {
    let scratch = Scratch::new("other");
    let settings = scratch.join("psxrs.ini");
    std::fs::write(&settings, "the owner's").expect("settings");
    let error = refusal(open(&scratch.0));
    assert!(error.contains("not a test run's"), "{error}");
    assert_eq!(
        std::fs::read_to_string(&settings).expect("read"),
        "the owner's"
    );
    let entries = std::fs::read_dir(&scratch.0).expect("entries").count();
    assert_eq!(entries, 1);
}

#[test]
fn two_runs_cannot_share_a_folder() {
    let scratch = Scratch::new("shared");
    let folder = scratch.join("run");
    let first = open(&folder).expect("first");
    assert!(refusal(open(&folder)).contains("another test run"));
    drop(first);
    open(&folder).expect("after it ended");
}

#[test]
fn shared_places_are_refused_whatever_their_spelling() {
    let scratch = Scratch::new("places");
    let build = [scratch.join("Build")];
    let saves = [scratch.join("local").join("psxrs")];
    let shared = Shared {
        beside: &build,
        apart: &saves,
    };
    let open = |folder: PathBuf| TestRun::open(&folder, true, shared);
    // A traversal spelling: the `x` step exists, so the shared check follows `x/..` and recovers
    // `Build` as written; a `..` over a part that does not exist stays as written (docs, `real`).
    let walk = scratch.join("x");
    std::fs::create_dir(&walk).expect("x for a traversal spelling");
    let spellings = [
        scratch.join("build"),
        scratch.join("BUILD"),
        walk.join("..").join("Build"),
        scratch.join("."),
    ];
    for folder in spellings {
        let error = refusal(open(folder.clone()));
        assert!(
            error.contains("other runs use"),
            "{}: {error}",
            folder.display()
        );
    }
    let inside = scratch.join("local").join("PSXRS").join("savedata");
    assert!(refusal(open(inside)).contains("is inside a place"));
    assert!(refusal(open(scratch.join("local"))).contains("is, or holds"));
    // a folder of its own inside the build folder, or with a similar name, is not shared
    open(scratch.join("Build").join("run")).expect("inside the build folder");
    open(scratch.join("Build2")).expect("a similar name");
}

#[test]
fn everything_is_inside_the_folder_and_said_so() {
    let scratch = Scratch::new("places-kept");
    let folder = scratch.join("run");
    let run = open(&folder).expect("run");
    assert_eq!(run.settings(), folder.join("psxrs.ini"));
    let text = run.lines().join("\n");
    assert!(text.contains("test run: on, in ") && text.contains("audio is silent"));
    for name in ["psxrs.ini", "run.log", "lift-run.log", "savedata", "data"] {
        let place = folder.join(name).display().to_string();
        assert!(text.contains(&place), "{name}: {text}");
    }
    assert!(run.places().iter().all(|(_, at)| at.starts_with(&folder)));
    run.check(&folder.join("captures").join("1.png"))
        .expect("inside");
    for outside in [scratch.join("1.png"), folder.join("..").join("1.png")] {
        assert!(run.check(&outside).is_err(), "{}", outside.display());
    }
}

#[test]
fn status_names_the_run_its_use_and_its_sound() {
    let scratch = Scratch::new("status");
    let folder = scratch.join("run");
    let run = TestRun::open(&folder, false, Shared::default()).expect("run");
    let first = format!("test_run {}\ntest_run_used 0\n", folder.display());
    assert!(run.status(7).starts_with(&first));
    run.note_use();
    let status = run.status(7);
    assert!(status.ends_with("test_run_used 1\ntest_run_audio on\ntest_run_window 7\n"));
    assert!(run.lines().join("\n").contains("audio is ON"));
}
