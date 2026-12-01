use super::{RunArgs, parse};
use crate::constants::play;

fn parsed(arguments: &[&str]) -> Result<RunArgs, &'static str> {
    let arguments: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
    parse(&arguments)
}

#[test]
fn every_switch_is_off_unless_given() {
    let wanted = RunArgs {
        package: "game_data".to_owned(),
        silent_audio: false,
        test_run: None,
    };
    assert_eq!(parsed(&["game_data"]), Ok(wanted));
}

#[test]
fn silent_audio_is_taken_on_either_side_of_the_package() {
    for arguments in [["--silent-audio", "game"], ["game", "--silent-audio"]] {
        let run = parsed(&arguments).expect("valid");
        assert!(run.silent_audio && run.package == "game");
        assert_eq!(run.test_run, None);
    }
}

/// A switch this program does not know is never ignored: the run would not be what was asked.
#[test]
fn anything_else_is_a_bad_invocation() {
    assert!(parsed(&[]).is_err());
    assert!(parsed(&["--silent-audio"]).is_err());
    assert!(parsed(&["game", "--silent-adio"]).is_err());
    assert!(parsed(&["game", "--test-rn", "D:\\run"]).is_err());
    assert!(parsed(&["game", "other"]).is_err());
    assert!(parsed(&["--silent-audio", "game", "--silent-audio"]).is_err());
}

#[test]
fn a_test_run_is_silent_unless_sound_is_asked_for() {
    for arguments in [
        &["game", "--test-run", "D:\\run"][..],
        &["--test-run", "D:\\run", "game"],
        &["--silent-audio", "--test-run", "D:\\run", "game"],
    ] {
        let run = parsed(arguments).expect("valid");
        assert_eq!(run.test_run.as_deref(), Some("D:\\run"));
        assert!(run.silent_audio && run.package == "game");
    }
    let loud = parsed(&["game", "--test-run", "D:\\run", "--sound"]).expect("valid");
    assert!(!loud.silent_audio);
    for arguments in [
        &["game", "--sound"][..],
        &["game", "--sound", "--silent-audio", "--test-run", "D:\\run"],
    ] {
        assert_eq!(parsed(arguments), Err(play::SOUND_IS_FOR_TEST_RUNS));
    }
}

/// Never a fall back to the shared folders.
#[test]
fn a_test_run_without_a_folder_is_refused_by_name() {
    for arguments in [
        &["game", "--test-run"][..],
        &["game", "--test-run", ""],
        &["game", "--test-run", " "],
        &["--test-run", "--sound", "game"],
    ] {
        assert_eq!(parsed(arguments), Err(play::TEST_RUN_NEEDS_FOLDER));
    }
}
