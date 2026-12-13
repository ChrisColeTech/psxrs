use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::super::{Submission, report};
use super::{Attempt, DRAWS, Handle, State, vk};
use crate::model::Error;
use crate::services::completion::{Completion, Done};

struct Generations(AtomicU64);

impl Completion for Generations {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("the report must never wait")
    }
    fn is_done(&self, serial: u64) -> bool {
        self.0.load(Ordering::Acquire) >= serial
    }
}

fn send(state: &mut State, serial: u64, owner: &Arc<Generations>) {
    let recording = state.open.remove(&7).unwrap_or_default();
    state.sent.push_back(Submission {
        number: serial,
        buffer: 7,
        recording,
        queued: None,
        done: Some(Done::new(owner.clone(), serial)),
    });
}

#[test]
fn reuse_keeps_the_old_timeline_draws_and_fence_generation() {
    let mut state = State::default();
    let owner = Arc::new(Generations(AtomicU64::new(0)));
    let buffers = [vk::CommandBuffer::from_raw(7)];
    let mut call = Attempt {
        timeline: 13,
        before: 20,
        after: 21,
        chained: false,
        early: true,
        fence: 8,
        failure: None,
    };
    for i in 1..=DRAWS + 1 {
        state.draw(7, i, format!("old draw [{i}]"));
    }
    send(&mut state, 1, &owner);
    state.attempted(&buffers, call);
    state.sent[0].queued = Some(1);
    assert!(!state.sent[0].done.as_ref().unwrap().is_done());
    owner.0.store(1, Ordering::Release);
    state.waited(7, true);
    state.draw(7, 1, "abandoned".into());
    state.draw(7, 1, "new draw".into());
    send(&mut state, 2, &owner);
    call.before = 21;
    call.after = 22;
    state.attempted(&buffers, call);
    state.failed(&buffers, vk::Result::ERROR_DEVICE_LOST);
    state.waited(7, false);
    state.attempted(&[], call); // Empty replacement never confirms the failed work.
    let text = report::text(&state);
    let (first, second) = text.split_once("submission 2,").unwrap();
    assert_eq!(first.matches("old draw").count(), DRAWS);
    assert!(!first.contains("old draw [1]"));
    assert!(first.contains("20->21") && first.contains("failure None"));
    assert!(first.contains("draw slot wait succeeded: true"));
    assert!(second.contains("draw slot wait succeeded: false"));
    assert!(second.contains("21->22") && second.contains("failure Some(-4)"));
    assert!(second.contains("queue unconfirmed") && second.contains("new draw"));
    assert!(!second.contains("old draw") && !second.contains("abandoned"));
    assert!(!state.sent[1].done.as_ref().unwrap().is_done());
}

struct Failed;

impl Completion for Failed {
    fn wait(&self, _: u64) -> Result<(), Error> {
        Err(Error::Driver("failed fence wait".into()))
    }
}

#[test]
fn a_failed_wait_is_ready_but_does_not_prove_a_finished_submission() {
    let mut state = State::default();
    let done = Done::new(Arc::new(Failed), 1);
    assert!(done.wait().is_err() && done.is_done());
    state.sent.push_back(Submission {
        number: 13909,
        queued: Some(13909),
        buffer: 7,
        recording: Default::default(),
        done: Some(done),
    });
    let text = report::text(&state);
    assert!(!text.contains(": finished,"), "{text}");
}
