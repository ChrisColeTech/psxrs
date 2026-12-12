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

const ONE: [u64; 5] = [1, 0, 0, 0, 0];

#[test]
fn an_unchanged_answer_is_taken_only_in_the_generation_it_was_made_in() {
    let mut memo = Memo::default();
    let look = (0x1000, 0x40, stamp(5));
    memo.at(ONE);
    assert_eq!(memo.get(&look), None);
    memo.keep(&look, (ONE, unchanged(9)));
    assert_eq!(memo.get(&look), Some(unchanged(9)));
    let other = (0x1000, 0x40, stamp(6));
    assert_eq!(memo.get(&other), None, "another stamp is another look");
    memo.at([2, 0, 0, 0, 0]);
    assert_eq!(memo.get(&look), None, "a fault: it is not taken");
    memo.at(ONE);
    assert_eq!(memo.get(&look), Some(unchanged(9)), "its generation's own");
    memo.keep(&look, ([2, 0, 0, 0, 0], unchanged(9)));
    assert_eq!(
        memo.get(&look),
        None,
        "made before a fault the reader has seen"
    );
    memo.at([2, 1, 0, 0, 0]);
    assert_eq!(memo.get(&look), None, "a device write");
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
    memo.keep(&look, ([0; 5], changed));
    assert_eq!(memo.get(&look), None);
    memo.keep(&look, ([0; 5], Watched::unknown()));
    assert_eq!(memo.get(&look), None);
    memo.keep(&(0x2000, 4, None), ([0; 5], unchanged(2)));
    assert_eq!(memo.get(&(0x2000, 4, None)), None, "a look with no stamp");
}

#[test]
fn past_the_most_the_answers_start_again() {
    let mut memo = Memo::default();
    memo.at([0; 5]);
    for at in 0..MOST as u64 {
        memo.keep(&(at * 0x1000, 4, stamp(1)), ([0; 5], unchanged(1)));
    }
    memo.keep(&(u64::MAX - 0x1000, 4, stamp(1)), ([0; 5], unchanged(1)));
    assert_eq!(memo.get(&(0, 4, stamp(1))), None);
    assert!(memo.get(&(u64::MAX - 0x1000, 4, stamp(1))).is_some());
}
