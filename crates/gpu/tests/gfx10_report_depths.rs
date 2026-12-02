#![allow(clippy::expect_used)]

//! The vertex z in a refused buffer's report, on physical device 1. Opt-in: `PSXRS_VULKAN=1`.
//! The draw log's switch is read once, so each case has a process of its own.

#[path = "support/gfx10_depths.rs"]
mod depths;
#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use depths::{clear, prepared, slope, test};
use words::context;

/// Set for the process that the test below starts.
const CHILD: &str = "PSXRS_TEST_REPORT_CHILD";
const SWITCH: &str = "PSXRS_X6_DRAW_LOG";

/// A draw that is refused (a depth bounds test, which isn't built), then one that would be
/// drawn. Prints the reason, with the report.
fn refuse() {
    let title = prepared().expect("a device");
    textured::positions(&title, slope([-0.25, 0.5], [1.0, 1.0]));
    let before = title.get(htile::AROUND.0, htile::AROUND.1);
    let mut first = test();
    first[2] = context(0x200, &[0x0070_07ba]);
    // Neither it nor what follows is done.
    first.truncate(7);
    let all = [clear(0.5), first, test()].concat();
    let error = title.submit(&all).expect_err("a bounds test");
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
    assert_eq!(title.queue.counts().htile_tests, 0, "nothing was tested");
    assert_eq!(title.get(htile::AROUND.0, htile::AROUND.1), before);
    println!("{error}");
}

/// Both draws have their z, the refused one too, and neither is drawn. Without the switch,
/// neither has it.
#[test]
fn a_report_has_the_z_of_every_draw_only_with_the_draw_log_on() {
    if std::env::var_os(CHILD).is_some() {
        return refuse();
    }
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    for (on, expected) in [(true, 2), (false, 0)] {
        let mut child = std::process::Command::new(std::env::current_exe().expect("this test"));
        let name = "a_report_has_the_z_of_every_draw_only_with_the_draw_log_on";
        child.args([name, "--exact", "--nocapture"]);
        child.env(CHILD, "1").env_remove(SWITCH);
        child.envs(on.then_some((SWITCH, "1")));
        let output = child.output().expect("a process");
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{shown}");
        assert!(shown.contains("the report reached the end: 2 draws"));
        let lines = || shown.lines().filter(|line| line.contains("  vertex z: "));
        assert_eq!(lines().count(), expected, "{shown}");
        for line in lines() {
            let wanted = "4 vertices, z from -0.25 to 0.5, 0 NaN, 0 not bound";
            assert!(line.contains(wanted), "{line}");
        }
    }
}
