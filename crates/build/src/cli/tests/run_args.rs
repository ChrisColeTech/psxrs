use super::{RunArgs, parse};

fn parsed(arguments: &[&str]) -> Option<RunArgs> {
    let arguments: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
    parse(&arguments)
}

#[test]
fn every_switch_is_off_unless_given() {
    let wanted = RunArgs {
        package: "game_data".to_owned(),
        silent_audio: false,
    };
    assert_eq!(parsed(&["game_data"]), Some(wanted));
}

#[test]
fn silent_audio_is_taken_on_either_side_of_the_package() {
    for arguments in [["--silent-audio", "game"], ["game", "--silent-audio"]] {
        let run = parsed(&arguments).expect("valid");
        assert!(run.silent_audio && run.package == "game");
    }
}

/// A switch this program does not know is never ignored: the run would not be what was asked.
#[test]
fn anything_else_is_a_bad_invocation() {
    assert_eq!(parsed(&[]), None);
    assert_eq!(parsed(&["--silent-audio"]), None);
    assert_eq!(parsed(&["game", "--silent-adio"]), None);
    assert_eq!(parsed(&["game", "other"]), None);
    assert_eq!(parsed(&["--silent-audio", "game", "--silent-audio"]), None);
}
