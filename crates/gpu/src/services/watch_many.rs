//! Forwarding `GuestAccess::watch_many` through memory that refuses some ranges (S7c-1): the
//! allowed looks go to the inner memory in one call, so it can make one report for them, and
//! each refused one answers "unknown" in its place, as `watch` does for it.

use os::watch::{Stamp, Watched};

type Look = (u64, u64, Option<Stamp>);

#[cfg(test)]
#[path = "tests/watch_forward.rs"]
mod watch_forward;

pub(crate) fn forward(
    looks: &[Look],
    allowed: impl Fn(&Look) -> bool,
    inner: impl FnOnce(&[Look]) -> Vec<Watched>,
) -> Vec<Watched> {
    // A check can land a pending write. Check once in order, and make no copies
    // unless the inner watch actually needs a shorter batch.
    let Some(first) = looks.iter().position(|look| !allowed(look)) else {
        let mut answers = inner(looks);
        answers.resize(looks.len(), Watched::unknown());
        return answers;
    };
    let mut kept = Vec::with_capacity(looks.len() - 1);
    kept.extend_from_slice(&looks[..first]);
    let mut mask = Vec::with_capacity(looks.len());
    mask.resize(first, true);
    mask.push(false);
    for look in &looks[first + 1..] {
        let take = allowed(look);
        mask.push(take);
        if take {
            kept.push(*look);
        }
    }
    let mut answers = inner(&kept).into_iter();
    mask.into_iter()
        .map(|allowed| match allowed {
            true => answers.next().unwrap_or_else(Watched::unknown),
            false => Watched::unknown(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_looks_are_unknown_in_place_and_the_rest_go_in_one_call() {
        let stamp = |epoch| Some(Stamp { epoch, layout: 0 });
        let looks = [
            (0x10, 4, stamp(1)),
            (0x20, 4, stamp(2)),
            (0x30, 4, stamp(3)),
        ];
        let mut calls = 0;
        let answers = forward(
            &looks,
            |&(address, _, _)| address != 0x20,
            |kept| {
                calls += 1;
                assert_eq!(kept, [looks[0], looks[2]]);
                kept.iter()
                    .map(|&(_, _, since)| Watched {
                        stamp: since,
                        unchanged: true,
                    })
                    .collect()
            },
        );
        assert_eq!(calls, 1);
        assert_eq!(answers.len(), 3);
        assert!(answers[0].unchanged && answers[2].unchanged);
        assert_eq!(answers[1], Watched::unknown());
        assert_eq!(answers[2].stamp, stamp(3));
    }
}
