//! The program verdict lines and the diagnostic skip. With no device.

use super::Verdicts;
use crate::model::Error;

const NAME: &str = "at 0x1071f41200 (hash c7982181)";

fn refusal() -> Result<(), Error> {
    Err(Error::Unsupported(
        "a gfx10 dispatch's program has no rule".into(),
    ))
}

#[test]
fn a_program_is_named_once_per_verdict() {
    let mut verdicts = Verdicts::new(false);
    let (result, line) = verdicts.judge(NAME, Ok(()));
    assert!(result.is_ok());
    assert_eq!(
        line.as_deref(),
        Some("gfx10 dispatch program at 0x1071f41200 (hash c7982181): ran")
    );
    assert_eq!(verdicts.judge(NAME, Ok(())).1, None, "once");
    let (result, line) = verdicts.judge(NAME, refusal());
    assert!(result.is_err(), "a refusal stops, as in a normal run");
    assert!(
        line.is_some_and(|it| it.contains(": refused: ")),
        "a new verdict"
    );
    assert_eq!(verdicts.judge(NAME, refusal()).1, None, "once");
}

#[test]
fn the_diagnostic_skips_refusals_and_only_refusals() {
    let mut verdicts = Verdicts::new(true);
    let (result, line) = verdicts.judge(NAME, refusal());
    assert!(
        result.is_ok(),
        "a refused dispatch is a no-op in the diagnostic"
    );
    let line = line.expect("a line");
    assert!(line.contains("SKIPPED (diagnostic, not run)"), "{line}");
    assert!(line.contains("has no rule"), "{line}");
    let device = Err(Error::Driver("device lost".into()));
    let (result, line) = verdicts.judge("at 0x20 (hash 2)", device);
    assert!(
        result.is_err(),
        "an error that is not a refusal still stops"
    );
    assert!(line.is_some_and(|it| !it.contains("SKIPPED")));
}
