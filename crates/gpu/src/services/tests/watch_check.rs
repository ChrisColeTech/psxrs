use os::watch::{Stamp, Watched};

use super::{DISAGREED, WatchChecks, slot};

fn looked(unchanged: bool) -> Watched {
    Watched {
        stamp: Some(Stamp::default()),
        unchanged,
    }
}

#[test]
fn each_use_is_counted_by_what_the_watch_said_and_the_compare_found() {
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
fn the_line_names_the_disagreements_and_is_empty_before_any_use() {
    assert_eq!(WatchChecks::default().line(), "");
    let checks = WatchChecks {
        unknown: 1,
        first: 2,
        changed_same: 3,
        changed_different: 4,
        agreed: 5,
        disagreed: 6,
    };
    let line = checks.line();
    assert!(line.starts_with("lift progress watch check: 21 texture uses; 1 unknown, 2 with"));
    assert!(
        line.contains("changed 7 (same bytes 3, different 4)"),
        "{line}"
    );
    assert!(
        line.contains("unchanged 11 (same bytes 5, different 6 = disagreements)"),
        "{line}"
    );
}
