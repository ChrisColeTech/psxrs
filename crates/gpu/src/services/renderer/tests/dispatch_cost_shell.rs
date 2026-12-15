use super::{Outcome, Registers, area};
use crate::constants::registers::*;
use crate::services::measured::dispatch_cost::tests::mode;
use crate::services::measured::{submit, take_measures};

fn exercise(enabled: bool) -> Vec<String> {
    let _mode = mode(enabled);
    let mut registers = Registers::new().unwrap();
    let submission = submit();
    let mut skip = Outcome::Error;
    assert!(area::select(&registers, &mut skip).unwrap().is_none());
    assert!(matches!(skip, Outcome::NoTarget));
    skip.note();
    registers.write(COLOR_CONTROL, &[1 << 4]).unwrap();
    registers.write(COLOR_TARGET_MASK, &[1]).unwrap();
    // 64 x 64 RGBA8.
    registers
        .write(COLOR_0_BASE, &[0x1000, 7, 63, 0, 10 << 2, 14])
        .unwrap();
    assert!(area::select(&registers, &mut skip).is_err(), "no viewport");
    Outcome::Error.note();
    registers.write(VIEWPORT_0, &[1f32.to_bits()]).unwrap();
    registers.write(SCREEN_SCISSOR, &[8, 8 | 32 << 16]).unwrap();
    assert!(area::select(&registers, &mut skip).unwrap().is_none());
    assert!(matches!(skip, Outcome::EmptyBefore));
    skip.note();
    for register in [SCREEN_SCISSOR, WINDOW_SCISSOR, GENERIC_SCISSOR] {
        registers.write(register, &[0, 96 | 96 << 16]).unwrap();
    }
    registers.write(SCREEN_SCISSOR, &[64]).unwrap();
    assert!(area::select(&registers, &mut skip).unwrap().is_none());
    assert!(matches!(skip, Outcome::EmptyClamp));
    skip.note();
    registers.write(SCREEN_SCISSOR, &[63]).unwrap();
    let area = area::select(&registers, &mut skip).unwrap().unwrap();
    assert_eq!((area.scissor.left, area.scissor.right), (63, 64));
    Outcome::local(true).note();
    let mid = take_measures();
    assert!(!mid.iter().any(|s| s.contains("source=done entered=5 ")));
    drop(submission);
    {
        let _submission = submit();
        Outcome::local(false).note();
        Outcome::handoff(true).note();
        Outcome::handoff(false).note();
    }
    Outcome::NoTarget.note();
    take_measures()
}

#[test]
fn target_viewport_and_scissor_priority_with_done_and_outside_separate() {
    assert!(!exercise(false).iter().any(|s| s.starts_with("draw-shell")));
    let lines = exercise(true);
    assert!(lines.iter().any(|s| s
        == "draw-shell v=1 source=done entered=8 accepted=4 \
        no_target=1 empty_before=1 empty_clamp=1 shell_error=1 local=1 local_error=1 \
        handoff=1 handoff_error=1"));
    assert!(
        lines
            .iter()
            .any(|s| s.contains("source=outside_open_swap entered=1 accepted=0 no_target=1"))
    );
    let _mode = mode(true);
    let lines = take_measures();
    assert_eq!(
        lines
            .iter()
            .filter(|s| s.starts_with("draw-shell") && s.contains("entered=0 "))
            .count(),
        2
    );
}
