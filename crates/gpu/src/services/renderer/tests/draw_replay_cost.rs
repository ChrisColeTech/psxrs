//! First compare each victim and each returned generation with passive
//! miss accounting. Then time identical full lookups with both probes off.

use super::*;
use crate::constants::KEPT_PROGRAMS;
use std::hint::black_box;
use std::time::Duration;

struct Input {
    key: u64,
    byte: u8,
    fail_next: bool,
}

fn stream(rounds: usize) -> Vec<Input> {
    let mut inputs = Vec::new();
    let cap = KEPT_PROGRAMS as u64;
    for round in 0..rounds {
        let byte = round as u8;
        for i in 0..3 * (cap + 1) {
            inputs.push(Input {
                key: i % (cap + 1),
                byte,
                fail_next: false,
            });
        }
        // All these keys are resident. Force changed bytes, validation
        // failures, successful replacements and failed remakes among hits.
        for i in 0..4 * cap {
            inputs.push(Input {
                key: 1 + (i * 73) % cap,
                byte: byte ^ u8::from(i % 29 == 0),
                fail_next: i % 97 == 0,
            });
        }
    }
    inputs
}

#[derive(Default, PartialEq)]
struct Results {
    calls: usize,
    makes: usize,
    errors: usize,
    reads: usize,
    looks: usize,
    bytes: usize,
    digest: u64,
}

#[derive(Default, PartialEq)]
struct Proof {
    victims: Vec<(usize, u64)>,
    generations: Vec<Option<(usize, u8)>>,
}

fn run<const PROOF: bool>(input: &[Input], indexed: bool) -> (Results, Proof, Duration) {
    let mut map = Sources::new(KEPT_PROGRAMS);
    map.0 = Store::select(KEPT_PROGRAMS, &Kind::Draw, indexed.then_some("1"));
    if PROOF {
        map.2 = Trace::selected(Kind::Draw, Some("1"));
    }
    let mut memory = Memory::default();
    let mut totals = Results::default();
    let mut proof = Proof::default();
    let start = Instant::now();
    for (i, event) in black_box(input).iter().enumerate() {
        totals.calls += 1;
        memory.byte = event.byte;
        if event.fail_next {
            memory.fail = memory.reads.load(Ordering::Relaxed) + 1;
        }
        let got = map.get(event.key, &memory, |guest| {
            totals.makes += 1;
            let mut code = [0; 512];
            guest
                .read(event.key, &mut code[..8])
                .map_err(|e| Error::Guest(e.to_string()))?;
            totals.bytes += 8;
            if event.fail_next {
                return Err(Error::Guest("synthetic remake failure".into()));
            }
            guest
                .read(event.key, &mut code)
                .map_err(|e| Error::Guest(e.to_string()))?;
            totals.bytes += code.len();
            Ok((i, code[511]))
        });
        let value = black_box(got.as_deref().ok().copied());
        totals.errors += usize::from(value.is_none());
        totals.digest = totals.digest.rotate_left(11)
            ^ value.map_or(u64::MAX, |(generation, b)| {
                generation as u64 * 256 + u64::from(b)
            });
        if PROOF {
            proof.generations.push(value);
            let trace = map.2.as_ref().expect("trace");
            let count = trace.rows.iter().map(|row| row.evictions).sum::<u64>();
            if count > proof.victims.len() as u64 {
                let key = *trace.recent.back().expect("actual victim");
                proof.victims.push((i, key));
                assert_eq!(count, proof.victims.len() as u64);
            }
        }
    }
    let elapsed = start.elapsed();
    totals.reads = memory.reads.into_inner();
    totals.looks = memory.looks.into_inner();
    if PROOF {
        let trace = map.2.as_ref().expect("trace");
        assert!(trace.replay.is_none());
        assert_eq!(trace.dropped, 0);
        let counts = Counts::from_rows(&trace.rows);
        assert_eq!(counts.bytes, totals.bytes as u64);
        assert_eq!(counts.attempts, totals.makes as u64);
        assert_eq!(counts.failed, totals.errors as u64);
        assert!(counts.changed > 0 && counts.read_failed > 0 && counts.replaced > 0);
    }
    (totals, proof, elapsed)
}

#[test]
fn same_lookup_stream_exact_victims_then_uninstrumented_abab() {
    let input = stream(if cfg!(debug_assertions) { 1 } else { 32 });
    let (reference, proof, _) = run::<true>(&input, false);
    let (other, indexed_proof, _) = run::<true>(&input, true);
    assert!(reference == other);
    assert!(proof.victims == indexed_proof.victims);
    assert!(proof.generations == indexed_proof.generations);
    assert!(proof.victims.len() > KEPT_PROGRAMS);
    assert!(reference.makes < reference.calls && reference.errors > 0);
    eprintln!(
        "draw_replay calls={} makes={} errors={} reads={} watches={} bytes={} victims={}",
        reference.calls,
        reference.makes,
        reference.errors,
        reference.reads,
        reference.looks,
        reference.bytes,
        proof.victims.len()
    );
    for indexed in [false, true, false, true] {
        let (actual, _, elapsed) = run::<false>(&input, indexed);
        assert!(actual == reference);
        let ns = elapsed.as_nanos() as f64 / actual.calls as f64;
        eprintln!("draw_replay indexed={indexed} total={elapsed:?} ns/op={ns:.2}");
    }
}
