use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::take;
use crate::constants::play;

/// A build folder with a package in it, its source, and the player's local data.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let name = format!("psxrs-cli-test-run-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        for folder in ["build/game_data", "source", "local/psxrs/savedata"] {
            std::fs::create_dir_all(path.join(folder)).expect("scratch");
        }
        Self(path)
    }

    /// Takes `folder` with `extra` set besides LOCALAPPDATA.
    fn take(&self, folder: &Path, extra: Option<(&str, &Path)>) -> Result<(), String> {
        let variable = |name: &str| -> Option<OsString> {
            match extra {
                Some((set, value)) if set == name => Some(value.into()),
                _ if name == "LOCALAPPDATA" => Some(self.0.join("local").into()),
                _ => None,
            }
        };
        let package = self.0.join("build").join("game_data");
        let source = self.0.join("source").display().to_string();
        take(folder, true, &package, &source, variable).map(|_| ())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_place_a_normal_run_uses_is_refused() {
    let scratch = Scratch::new("places");
    for shared in [
        "build",
        "build/game_data",
        "build/game_data/run",
        "source/run",
        "local",
        "local/psxrs/savedata/run",
    ] {
        let result = scratch.take(&scratch.0.join(shared), None);
        let error = result.expect_err(shared);
        assert!(error.starts_with("test run refused: "), "{shared}: {error}");
    }
    let build = std::fs::read_dir(scratch.0.join("build")).expect("build");
    assert_eq!(build.count(), 1, "nothing was written");
    scratch
        .take(&scratch.0.join("build").join("runs").join("1"), None)
        .expect("a folder of its own");
}

#[test]
fn variables_that_lead_elsewhere_are_refused_before_anything_is_made() {
    let scratch = Scratch::new("variables");
    let folder = scratch.0.join("run");
    for name in play::PLACE_ENVS {
        let result = scratch.take(&folder, Some((name, &folder)));
        let error = result.expect_err(name);
        assert!(error.ends_with(name), "{error}");
        assert!(!folder.exists(), "{name}");
    }
    for name in play::DUMP_ENVS {
        let outside = scratch.0.join("dump");
        let error = scratch
            .take(&folder, Some((name, &outside)))
            .expect_err(name);
        assert!(error.contains(name), "{error}");
        scratch
            .take(&folder, Some((name, &folder.join("dump"))))
            .expect("inside the run's folder");
    }
    let empty = Some(("LOCALAPPDATA", Path::new("")));
    let error = scratch.take(&folder, empty).expect_err("no local data");
    assert_eq!(error, play::NO_LOCAL_DATA);
}

/// G49: a run on a machine with no audio output device plays silent and says why, instead of
/// stopping at its first port; a run asked to be silent says that, device or not.
#[test]
fn a_run_without_an_audio_device_is_silent_and_says_so() {
    use super::silence;
    assert_eq!(silence(false, false, true), None);
    assert_eq!(silence(false, false, false), Some(play::NO_AUDIO_DEVICE));
    assert_eq!(silence(true, false, false), Some(play::AUDIO_IS_SILENT));
    assert_eq!(silence(true, true, true), Some(play::TEST_RUN_IS_SILENT));
}
