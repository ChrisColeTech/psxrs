use super::*;
use std::cell::Cell;
use std::hint::black_box;
use std::time::Instant;

fn answer(epoch: u64) -> Watched {
    Watched {
        stamp: Some(Stamp { epoch, layout: 1 }),
        unchanged: true,
    }
}

#[test]
fn all_allowed_borrows_the_input_and_returns_the_inner_answers_in_place() {
    let looks = [(1, 4, None), (1, 4, None), (2, 8, None)];
    let answers = vec![answer(1), answer(2), answer(3)];
    let storage = answers.as_ptr();
    let actual = forward(
        &looks,
        |_| true,
        |batch| {
            assert!(std::ptr::eq(batch, &looks[..]));
            answers
        },
    );
    assert_eq!(actual.as_ptr(), storage);
    assert_eq!(actual, [answer(1), answer(2), answer(3)]);
}

#[test]
fn every_refusal_pattern_preserves_checks_order_duplicates_and_answer_positions() {
    for len in 0..=6 {
        let looks: Vec<Look> = (0..len).map(|i| (i % 2, 4, None)).collect();
        for mask in 0..1 << len {
            let permits = |i: usize| mask & (1 << i) != 0;
            let kept: Vec<_> = (0..looks.len())
                .filter(|&i| permits(i))
                .map(|i| looks[i])
                .collect();
            // Also cover a backing watch returning too many or too few answers.
            for returned in [0, kept.len().saturating_sub(1), kept.len(), kept.len() + 1] {
                let checked = Cell::new(0);
                let mut calls = 0;
                let allowed = |look: &Look| {
                    let i = checked.get();
                    assert_eq!(*look, looks[i]);
                    checked.set(i + 1);
                    permits(i)
                };
                let actual = forward(&looks, allowed, |batch| {
                    assert_eq!(checked.get(), looks.len());
                    assert_eq!(batch, kept);
                    calls += 1;
                    (0..returned as u64).map(answer).collect()
                });
                assert_eq!(calls, 1);
                let mut expected = vec![Watched::unknown(); looks.len()];
                for (epoch, i) in (0..looks.len())
                    .filter(|&i| permits(i))
                    .take(returned)
                    .enumerate()
                {
                    expected[i] = answer(epoch as u64);
                }
                assert_eq!(actual, expected);
            }
        }
    }
}

/// Opt-in CPU cost of forwarding alone, including a fresh answer vector from the inner
/// watch. No OS query, contention or device. Vary the refused index between batches.
#[test]
#[ignore = "release microbenchmark; run alone with --ignored --nocapture"]
fn watch_forward_cost() {
    const BATCHES: usize = 50_000;
    for size in [1, 4, 12, 20, 32] {
        let looks: Vec<Look> = (0..size)
            .map(|i| {
                (
                    i,
                    64,
                    Some(Stamp {
                        epoch: i,
                        layout: 1,
                    }),
                )
            })
            .collect();
        for mixed in [false, true] {
            let mut samples = [0; 9];
            for ns in &mut samples {
                let begin = Instant::now();
                for i in 0..BATCHES {
                    let refused = black_box(if mixed { i as u64 % size } else { u64::MAX });
                    let answers = forward(
                        black_box(&looks),
                        |look| look.0 != refused,
                        |batch| {
                            black_box(batch)
                                .iter()
                                .map(|look| Watched {
                                    stamp: look.2,
                                    unchanged: true,
                                })
                                .collect()
                        },
                    );
                    black_box(answers);
                }
                *ns = begin.elapsed().as_nanos() / BATCHES as u128;
            }
            samples.sort_unstable();
            eprintln!(
                "looks={size} mixed={mixed} ns={} samples={samples:?}",
                samples[4]
            );
        }
    }
}
