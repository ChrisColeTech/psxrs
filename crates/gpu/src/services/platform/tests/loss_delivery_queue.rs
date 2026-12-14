use super::super::{KEPT_BINDINGS, KEPT_SUBMISSIONS, Recording, STATE};
use super::loss_delivery::{MAX_BYTES, Tail};
use super::{Binding, State, Submission, Work, text};
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use sha2::{Digest, Sha256};
use std::sync::Arc;

struct Sentinel;

impl Completion for Sentinel {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("unexpected wait");
    }

    fn is_done(&self, _: u64) -> bool {
        eprintln!("POLL_DONE");
        false
    }
}

impl Drop for Sentinel {
    fn drop(&mut self) {
        eprintln!("UNSAFE_DROP");
    }
}

fn send(state: &mut State, recording: Recording) {
    state.numbered += 1;
    state.sent.push_back(Submission {
        number: state.numbered,
        queued: Some(state.numbered),
        buffer: state.numbered,
        recording,
        done: None,
    });
}

// The normalized last 42 rows from FL60-LOSS-AUDIT, with synthetic keys and handles.
fn signature() -> State {
    let mut state = State::default();
    for (program, groups, times) in [
        (0xa16fa93a, 1, 1),
        (0x4f62c46c, 1, 2),
        (0x929b8015, 2, 2),
        (0x4f62c46c, 1, 2),
        (0x929b8015, 2, 2),
        (0xd7fe6238, 2, 4),
    ] {
        let mut recording = Recording::default();
        let mut lane = |n, count| {
            for _ in 0..count {
                recording.add(Binding {
                    work: Work::Lane,
                    pipeline: 1,
                    key: 2,
                    program,
                    groups: [n, 1, 1],
                });
            }
        };
        lane(groups, times);
        if state.numbered == 4 {
            for repeats in [[1, 3, 1, 1, 3, 1], [1, 3, 1, 1, 3, 1], [3, 15, 5, 3, 15, 5]] {
                for (n, count) in [198, 9, 8, 193, 13, 11].into_iter().zip(repeats) {
                    lane(n, count);
                }
            }
        }
        send(&mut state, recording);
    }
    let a = (0xdf12508ff5103a67, 0xdfefec4a0ffb3a7c);
    let b = (a.0, 0x0a946e5b5052c3dc);
    let c = (0x67899446bd9789f9, 0x40e452571fb6c89a);
    let d = (0xd45e54953a20e791, 0xcc9b7844e22a4edb);
    let e = (0x3ea57b89f71a5f78, 0xf9f74cadaebfe736);
    let f = (e.0, 0xb5848288288cbd4a);
    let g = (0x19701eff378ffcd0, 0x9dfb63dc903ad361);
    let mut draws = Recording::default();
    for (count, (key, program)) in [
        (3, a),
        (3, a),
        (3, b),
        (35136, c),
        (10092, c),
        (6219, c),
        (6921, c),
        (6990, c),
        (5286, c),
        (13809, c),
        (3, b),
        (246, d),
        (18, d),
        (504, d),
        (12, e),
        (72, d),
        (462, f),
        (246, g),
    ] {
        if count == 504 {
            send(&mut state, std::mem::take(&mut draws));
        }
        draws.add(Binding {
            work: Work::Draw,
            pipeline: draws.total + 1,
            key,
            program,
            groups: [count, if count == 504 { 2 } else { 1 }, 0],
        });
    }
    send(&mut state, draws);
    state.sent.back_mut().unwrap().queued = None;
    state.sent.swap(1, 6);
    state
}

// Only the library has the producer module hosting the isolated child.
#[allow(dead_code)]
pub(in crate::services::platform) fn in_child(busy: bool, action: impl FnOnce()) {
    let mut state = signature();
    state.sent.front_mut().unwrap().done = Some(Done::new(Arc::new(Sentinel), 1));
    *STATE.try_lock().unwrap() = Some(state);
    let _held = busy.then(|| STATE.try_lock().unwrap());
    action();
}

fn rows(output: &str) -> Vec<&str> {
    output
        .lines()
        .map(str::trim)
        .filter(|s| s.starts_with("lane key ") || s.starts_with("draw pipeline 0x"))
        .collect()
}

#[test]
fn loss_delivery_preserves_the_audited_signature_and_queue_order() {
    let state = signature();
    let mut out = String::new();
    Tail::copy(&state).write(&mut out);
    assert!(out.contains("submission 8, queue unconfirmed"));
    assert!(out.contains("rows=42 truncated=false"));
    let full = text(&state);
    assert_eq!(rows(&out), rows(&full));
    let normalized: Vec<_> = rows(&out)
        .into_iter()
        .map(|row| {
            let mut words: Vec<_> = row.split_whitespace().collect();
            words.remove(2); // lane key or draw pipeline handle
            words.retain(|s| !s.starts_with("0x")); // lane pipeline handle
            words.join(" ")
        })
        .collect();
    assert_eq!(
        format!("{:x}", Sha256::digest(normalized.join("\n"))),
        "153073613faf57cfd3e4d22361399ea098e92fd89d21ba6da2c9b9cbd8a4065b"
    );
}

#[test]
fn loss_delivery_keeps_a_bounded_suffix_including_ring_overflow() {
    let mut state = State::default();
    for i in 0..KEPT_SUBMISSIONS {
        let mut recording = Recording::default();
        for n in 0..=KEPT_BINDINGS {
            recording.add(Binding {
                work: Work::Draw,
                pipeline: u64::MAX - n as u64,
                key: u64::MAX,
                program: i as u64,
                groups: [u32::MAX, u32::MAX, 0],
            });
        }
        send(&mut state, recording);
    }
    let mut out = String::new();
    Tail::copy(&state).write(&mut out);
    assert!(out.contains("shown=0/49 truncated=true"));
    assert!(out.contains("shown=48/49 truncated=true"));
    assert_eq!(rows(&out).len(), 48);
    assert!(
        rows(&out)
            .iter()
            .all(|s| s.contains("pixel module 0000000000000017"))
    );
    assert!(out.len() < MAX_BYTES);
}
