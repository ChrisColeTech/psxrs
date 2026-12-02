use os::watch::{Stamp, Watched};

use super::{DISAGREED, WatchChecks, skips, slot};

fn looked(unchanged: bool) -> Watched {
    Watched {
        stamp: Some(Stamp::default()),
        unchanged,
    }
}

#[test]
fn skipping_takes_the_kept_image_only_when_unchanged_with_kept_bytes() {
    let checking = false;
    assert!(skips(&looked(true), true, checking));
    assert!(
        !skips(&looked(true), false, checking),
        "nothing kept of that length"
    );
    assert!(!skips(&looked(false), true, checking), "changed");
    assert!(
        !skips(&Watched::unknown(), true, checking),
        "memory couldn't say"
    );
}

#[test]
fn checking_never_skips() {
    let checking = true;
    assert!(!skips(&looked(true), true, checking));
    assert!(!skips(&looked(false), true, checking));
    assert!(!skips(&Watched::unknown(), true, checking));
}

#[test]
fn each_read_use_is_counted_by_what_the_watch_said_and_the_compare_found() {
    assert_eq!(
        slot(&Watched::unknown(), true, false),
        0,
        "memory couldn't say"
    );
    assert_eq!(
        slot(&looked(true), false, false),
        1,
        "nothing kept to compare with"
    );
    assert_eq!(slot(&looked(false), true, true), 2);
    assert_eq!(slot(&looked(false), true, false), 3);
    assert_eq!(slot(&looked(true), true, true), 4, "agreed");
    assert_eq!(slot(&looked(true), true, false), DISAGREED);
}

#[test]
fn the_line_names_skips_and_disagreements_and_is_empty_before_any_use() {
    assert_eq!(WatchChecks::default().line("texture"), "");
    let checks = WatchChecks {
        unknown: 1,
        first: 2,
        changed_same: 3,
        changed_different: 4,
        agreed: 5,
        disagreed: 6,
        skipped: 7,
    };
    let line = checks.line("texture");
    assert!(checks.line("stream").contains(" 28 stream uses;"));
    assert!(line.starts_with("lift progress watch check: 28 texture uses; 1 unknown, 2 with"));
    assert!(
        line.contains("changed 7 (same bytes 3, different 4)"),
        "{line}"
    );
    assert!(
        line.contains(
            "unchanged 18 (skipped 7; checked: same bytes 5, different 6 = disagreements)"
        ),
        "{line}"
    );
}
