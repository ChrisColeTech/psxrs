use std::cell::RefCell;

use super::LiveReads;
use crate::constants::opcodes::DISPATCH_DIRECT;
use crate::services::measured::dispatch_cost::{self, Part, Path, scope};
use crate::services::measured::{packet, submit, take_measures};

struct Guard<'a>(&'a RefCell<Vec<&'static str>>, &'static str);

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().push(self.1);
    }
}

fn run(enabled: bool) -> (Vec<&'static str>, Vec<String>) {
    let _mode = dispatch_cost::tests::mode(enabled);
    let log = RefCell::new(Vec::new());
    let mut live = LiveReads::default();
    let call = |live: &mut LiveReads, stored: Option<&[(u64, u64)]>, fail: &str| {
        let _before = scope(Part::Before);
        live.before_with(
            stored,
            || {
                log.borrow_mut().push("send");
                if fail == "send" {
                    return Err("send");
                }
                Ok(Guard(&log, "drop send"))
            },
            || {
                log.borrow_mut().push("device");
                if fail == "device" {
                    return Err("device");
                }
                Ok(Guard(&log, "drop device"))
            },
        )
    };
    {
        let _submit = submit();
        packet(DISPATCH_DIRECT, &[1; 3], || {
            dispatch_cost::program(10);
            dispatch_cost::path(Path::Lane);
            live.reads(100, 16);
            call(&mut live, Some(&[]), "")?;
            call(&mut live, Some(&[(116, 4)]), "")?;
            assert!(log.borrow().is_empty());
            call(&mut live, Some(&[(115, 4)]), "")?;
            assert_eq!(log.borrow().last(), Some(&"drop device"));
            call(&mut live, None, "")
        })
        .unwrap();
    }
    for failure in ["send", "device"] {
        let _submit = submit();
        live.reads(100, 16);
        let result = packet(DISPATCH_DIRECT, &[1; 3], || {
            dispatch_cost::program(11);
            dispatch_cost::path(Path::Wave);
            call(&mut live, None, failure)
        });
        assert_eq!(result, Err(failure));
        assert!(!live.unsent(None), "the check consumed the unsent ranges");
        assert!(live.read_at(Some((100, 4))), "host protection remains");
    }
    (log.into_inner(), take_measures())
}

#[test]
fn real_ranges_skip_or_send_once_and_release_in_order_even_on_failure() {
    let (off, plain) = run(false);
    let (on, lines) = run(true);
    assert_eq!(off, on);
    assert_eq!(
        on,
        [
            "send",
            "drop send",
            "device",
            "drop device",
            "send",
            "send",
            "drop send",
            "device"
        ]
    );
    assert!(!plain.iter().any(|s| s.starts_with("dispatch-")));
    let rows: Vec<_> = lines
        .iter()
        .filter(|s| s.starts_with("dispatch-before v=1 "))
        .collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[0].contains("total calls=6 stored_none=3 stored_some=3 skipped=3 sent=2"));
    assert!(rows[0].contains("completed=1 errors=2 send_errors=1 device_errors=1"));
    assert!(rows[1].contains("path=Lane program=000000000000000a calls=4 stored_none=1"));
    assert!(rows[1].contains("stored_some=3 skipped=3 sent=1 completed=1 errors=0"));
    assert!(rows[2].contains("path=Wave program=000000000000000b calls=2 stored_none=2"));
    assert!(rows[2].contains("skipped=0 sent=1 completed=0 errors=2"));
    assert!(rows[2].contains("send_errors=1 device_errors=1"));
    assert!(rows.iter().all(|s| s.ends_with("invalid=0")));
}
