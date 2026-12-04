//! Forwarding `GuestAccess::watch_many` through memory that refuses some ranges (S7c-1): the
//! allowed looks go to the inner memory in one call, so it can make one report for them, and
//! each refused one answers "unknown" in its place, as `watch` does for it.

use os::watch::{Stamp, Watched};

type Look = (u64, u64, Option<Stamp>);

pub(crate) fn forward(
    looks: &[Look],
    allowed: impl Fn(&Look) -> bool,
    inner: impl FnOnce(&[Look]) -> Vec<Watched>,
) -> Vec<Watched> {
    let allowed: Vec<bool> = looks.iter().map(allowed).collect();
    let kept: Vec<Look> = looks
        .iter()
        .zip(&allowed)
        .filter_map(|(look, allowed)| allowed.then_some(*look))
        .collect();
    let mut answers = inner(&kept).into_iter();
    allowed
        .into_iter()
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
