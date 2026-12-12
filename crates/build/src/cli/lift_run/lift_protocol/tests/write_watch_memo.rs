use os::watch::{Stamp, Watched};

use super::{MOST, Memo};

fn stamp(epoch: u64) -> Option<Stamp> {
    Some(Stamp { epoch, layout: 3 })
}

fn unchanged(epoch: u64) -> Watched {
    Watched {
        stamp: stamp(epoch),
        unchanged: true,
    }
}

#[test]
fn an_unchanged_answer_is_kept_until_the_generation_moves() {
    let mut memo = Memo::default();
    let look = (0x1000, 0x40, stamp(5));
    memo.at([1, 0, 0, 0, 0]);
    assert_eq!(memo.get(&look), None);
    memo.keep(&look, unchanged(9));
    assert_eq!(memo.get(&look), Some(unchanged(9)));
    assert_eq!(
        memo.get(&(0x1000, 0x40, stamp(6))),
        None,
        "another stamp is another look"
    );
    memo.at([1, 0, 0, 0, 0]);
    assert_eq!(
        memo.get(&look),
        Some(unchanged(9)),
        "the same generation keeps it"
    );
    memo.at([2, 0, 0, 0, 0]);
    assert_eq!(memo.get(&look), None, "a fault drops every answer");
    memo.keep(&look, unchanged(9));
    memo.at([2, 1, 0, 0, 0]);
    assert_eq!(memo.get(&look), None, "so does a device write");
}

#[test]
fn only_unchanged_stamped_answers_of_stamped_looks_are_kept() {
    let mut memo = Memo::default();
    memo.at([0; 5]);
    let look = (0x2000, 4, stamp(1));
    let changed = Watched {
        stamp: stamp(2),
        unchanged: false,
    };
    memo.keep(&look, changed);
    assert_eq!(memo.get(&look), None);
    memo.keep(&look, Watched::unknown());
    assert_eq!(memo.get(&look), None);
    memo.keep(&(0x2000, 4, None), unchanged(2));
    assert_eq!(memo.get(&(0x2000, 4, None)), None, "a look with no stamp");
}

#[test]
fn past_the_most_the_answers_start_again() {
    let mut memo = Memo::default();
    memo.at([0; 5]);
    for at in 0..MOST as u64 {
        memo.keep(&(at * 0x1000, 4, stamp(1)), unchanged(1));
    }
    memo.keep(&(u64::MAX - 0x1000, 4, stamp(1)), unchanged(1));
    assert_eq!(memo.get(&(0, 4, stamp(1))), None);
    assert!(memo.get(&(u64::MAX - 0x1000, 4, stamp(1))).is_some());
}
