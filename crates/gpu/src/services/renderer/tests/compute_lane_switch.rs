//! Run both the selector suite and the visit witness with fresh process-local switches.

use std::process::Command;

use super::super::{Source, TEXTURE, program, select};
use super::{
    GROUP, LaneFor, LaneModule, LaneState, Memory, Probe, VISITS, descriptors, loads, run,
};

const SWITCH: &str = "PSXRS_LANE_REACH";

#[test]
fn selected_entry_visits() {
    let enabled = std::env::var(SWITCH).as_deref() == Ok("1");
    let mut binary = loads(1);
    let key = (3, GROUP, 24);
    let mut state = LaneState::default();
    let mut held = LaneFor::default();
    let mut ids = Vec::new();
    VISITS.set([0; 2]);
    for bytes in [12, 12, 11, 12] {
        binary.registers.user_sgprs[2] = bytes;
        let entry = state.module(key, &held, &binary, false).unwrap();
        assert_eq!(entry.reach().is_some(), enabled);
        ids.push(entry.key);
        let run = run(entry, entry.key, &binary.registers.user_sgprs, &held);
        let guest = Memory(Vec::new());
        let (_, next) = descriptors(&run, &guest, &mut |_| None, &mut Probe::start()).unwrap();
        if let Some(next) = next {
            held = next;
        }
    }
    let entry = state.module(key, &held, &binary, false).unwrap();
    assert_eq!(entry.key, ids[1]);
    assert_eq!(ids[1], ids[2]);
    let visits = VISITS.get();
    assert_eq!(visits, if enabled { [0, 4] } else { [4, 0] });
    VISITS.set([0; 2]);
    let raw = run(
        &entry.shader,
        entry.key,
        &binary.registers.user_sgprs,
        &held,
    );
    let empty = Memory(Vec::new());
    descriptors(&raw, &empty, &mut |_| None, &mut Probe::start()).unwrap();
    assert_eq!(VISITS.get(), [1, 0]);
    let (invalid, guest) = program(Source::S4, 14, TEXTURE);
    let mut negative = LaneState::default();
    assert!(select(&mut negative, &invalid, &guest).is_err());
    let refused = negative.modules.values().filter(|e| e.is_err()).count();
    assert_eq!(refused, 1);
    println!("reach-witness {visits:?} ids={ids:?} standalone=scan refused={refused}");
}

#[test]
fn fresh_switch_processes() {
    let mut previous = None;
    for value in [None, Some("0"), Some("invalid"), Some("1")] {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.env_remove(SWITCH).env_remove("PSXRS_VULKAN");
        if let Some(value) = value {
            child.env(SWITCH, value);
        }
        let process = child
            .args([
                "compute_lane::tests::",
                "--skip",
                "fresh_switch_processes",
                "--skip",
                "::device::",
                "--test-threads=1",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let pid = process.id();
        let output = process.wait_with_output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{value:?}: {text}\n{errors}");
        let evidence = |tag| text.split_once(tag).unwrap().1.lines().next().unwrap();
        let witness = evidence("reach-witness ");
        let mix = evidence("reach-mix ");
        let (counts, identity) = witness.split_once(" ids=").unwrap();
        let expected = if value == Some("1") {
            "[0, 4]"
        } else {
            "[4, 0]"
        };
        assert_eq!(counts, expected);
        let selection = format!("{identity} {mix}");
        assert_eq!(
            previous.get_or_insert_with(|| selection.clone()),
            &selection
        );
        println!("switch={value:?} pid={pid} {witness} {mix}");
        for line in text.lines().filter(|l| l.contains("reach-cost ")) {
            println!("{line}");
        }
    }
}
