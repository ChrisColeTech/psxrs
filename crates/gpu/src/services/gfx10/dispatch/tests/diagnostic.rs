//! The program verdict lines and the diagnostic skip of draws and dispatches. With no device.

use super::Verdicts;
use crate::model::Error;

const NAME: (&str, &str) = ("dispatch", "at 0x1071f41200 (hash c7982181)");
const DRAW: (&str, &str) = (
    "draw",
    "programs: vertex 0x10 (hash 1), pixel 0x20 (hash 2)",
);

fn refusal() -> Result<(), Error> {
    Err(Error::Unsupported(
        "a gfx10 dispatch's program has no rule".into(),
    ))
}

#[test]
fn a_program_is_named_once_per_verdict() {
    let mut verdicts = Verdicts::new(false);
    let (result, lines) = verdicts.judge(NAME, Ok(()));
    assert!(result.is_ok());
    assert_eq!(
        lines,
        ["gfx10 dispatch program at 0x1071f41200 (hash c7982181): ran"]
    );
    assert!(verdicts.judge(NAME, Ok(())).1.is_empty(), "once");
    let (result, lines) = verdicts.judge(NAME, refusal());
    assert!(result.is_err(), "a refusal stops, as in a normal run");
    assert!(lines[0].contains(": refused: "), "a new verdict");
    let again = verdicts.judge(NAME, refusal()).1;
    assert!(again[0].contains("met 2 times"), "its count, not a repeat");
    assert!(verdicts.judge(NAME, refusal()).1.is_empty(), "not the 3rd");
}

#[test]
fn the_diagnostic_skips_refusals_of_draws_and_dispatches_only() {
    let mut verdicts = Verdicts::new(true);
    for program in [NAME, DRAW] {
        let (result, lines) = verdicts.judge(program, refusal());
        assert!(result.is_ok(), "a refusal is a no-op in the diagnostic");
        assert!(
            lines[0].contains("SKIPPED (diagnostic, not run)"),
            "{lines:?}"
        );
    }
    let shader = Err(Error::Shader("a Pixel program: no rule".into()));
    assert!(verdicts.judge(DRAW, shader).0.is_ok(), "a compile refusal");
    let device = Err(Error::Driver("device lost".into()));
    let (result, lines) = verdicts.judge(("draw", "other"), device);
    assert!(
        result.is_err(),
        "an error that is not a refusal still stops"
    );
    assert!(!lines[0].contains("SKIPPED"));
}

#[test]
fn a_failure_that_follows_a_skip_is_a_consequence_and_counts_are_kept() {
    let mut verdicts = Verdicts::new(true);
    let missing = || Err(Error::Driver("no render target at 0x1000".into()));
    let early = verdicts.judge(DRAW, missing());
    assert!(
        early.0.is_err(),
        "with nothing skipped, a missing target is a fault"
    );
    for _ in 0..4 {
        assert!(verdicts.judge(NAME, refusal()).0.is_ok());
    }
    let (result, lines) = verdicts.judge(DRAW, missing());
    assert!(result.is_ok());
    assert!(lines[0].contains("CONSEQUENCE"), "{lines:?}");
    let totals = verdicts.totals();
    assert!(
        totals[1].contains("4 x gfx10 dispatch program"),
        "{totals:?}"
    );
    assert!(totals[2].contains("1 x gfx10 draw program"), "{totals:?}");
}

#[test]
fn a_read_of_a_targets_memory_is_skipped_as_a_refusal() {
    let mut verdicts = Verdicts::new(true);
    let read = || {
        Err(Error::Guest(
            "0x48000 bytes at 0x1000 are in the render target at 0x800, whose memory does not \
             hold what was drawn"
                .into(),
        ))
    };
    let (result, lines) = verdicts.judge(NAME, read());
    assert!(result.is_ok());
    assert!(lines[0].contains("SKIPPED"), "{lines:?}");
    let other = Err(Error::Guest("an address that is not mapped".into()));
    assert!(
        verdicts.judge(NAME, other).0.is_err(),
        "another guest error"
    );
}

/// The log never cuts a refusal: the whole reason is in the line, and the position follows.
#[test]
fn a_refusal_line_keeps_its_whole_reason_and_names_its_packet() {
    let reason = format!(
        "Sgpr(16) does not hold 8 consecutive words {}",
        "w".repeat(3000)
    );
    let mut verdicts = Verdicts::new(true);
    let long = Err(Error::Unsupported(reason.clone()));
    let line = verdicts.judge(NAME, long).1.remove(0);
    assert!(line.contains(&reason) && super::refusal_line(&line));
    super::at(0x0010_4b2c_0040, 1593);
    assert_eq!(
        super::position(),
        "PM4 word 1593 of the buffer at 0x104b2c0040"
    );
    // A program that ran, and the totals rows, take no tail.
    assert!(!super::refusal_line(
        "gfx10 dispatch program at 0x1 (hash 2): ran"
    ));
    assert!(!super::refusal_line("  3 x gfx10 draw program refused"));
}

#[test]
fn a_refused_program_says_how_often_it_is_met_at_powers_of_two() {
    let mut verdicts = Verdicts::new(true);
    let lines: Vec<_> = (0..5)
        .flat_map(|_| verdicts.judge(NAME, refusal()).1)
        .collect();
    assert_eq!(lines.len(), 3, "the 1st, 2nd, 4th: {lines:?}");
    assert!(lines[2].contains("met 4 times"), "{lines:?}");
}
