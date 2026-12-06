//! A timed mapping command passes its result through and is counted with its kind.

use std::time::Duration;

use super::{take, timed};

#[test]
fn a_timed_command_is_counted_with_its_kind() {
    let code = timed("UnmapToPrt", || {
        std::thread::sleep(Duration::from_millis(30));
        7u64
    });
    assert_eq!(code, 7, "the command's result is passed through");
    let time = take();
    assert!(time.commands >= 1);
    let (most, kind) = time.longest.expect("a longest command");
    assert!(
        most >= 30_000 && time.us >= most,
        "{most} us of {} us",
        time.us
    );
    assert_eq!(kind, "\"UnmapToPrt\"");
}
