//! A proof poll can block on a fence whose proxy assignment needs `submitted`.
//! Never poll or release the last owner under the history mutex.
use super::{Done, Handle, History, KEPT_SUBMISSIONS, State, Submission, probe, using, vk};

/// Only consider the prefix that predates this handoff. Stop at a probe snapshot.
fn front(state: &State, before: u64) -> Option<(u64, Done)> {
    let first = state.sent.front().filter(|it| it.number < before)?;
    Some((first.number, first.done.clone()?))
}

pub(super) fn sent(history: &History, buffer: u64, done: &Done, proof: probe::Proof) {
    let (number, evicted, mut candidate) = using(history, |state| {
        let mut recording = state.open.remove(&buffer).unwrap_or_default();
        let done = proof.is_none().then(|| done.clone());
        recording.arm(proof);
        state.numbered += 1;
        // Publish in handoff order even if a poll stalls. Enforce the cap immediately.
        let evicted = if state.sent.len() == KEPT_SUBMISSIONS {
            state.sent.pop_front()
        } else {
            None
        };
        state.sent.push_back(Submission {
            number: state.numbered,
            queued: None,
            buffer,
            recording,
            done,
        });
        (state.numbered, evicted, front(state, state.numbered))
    });
    // If the old head was pending, capacity alone evicted it. Don't prune past it.
    if let Some(old) = evicted
        && !old.done.as_ref().is_some_and(Done::is_done)
    {
        return;
    }
    while let Some((id, done)) = candidate {
        if !done.is_done() {
            break;
        }
        let (removed, next) = using(history, |state| {
            // A concurrent sender may have removed this generation and reused its buffer.
            if state.sent.front().is_none_or(|it| it.number != id) {
                return (None, None);
            }
            (state.sent.pop_front(), front(state, number))
        });
        drop(removed);
        candidate = next;
    }
}

pub(super) fn submitted(history: &History, buffers: &[vk::CommandBuffer]) {
    using(history, |state| {
        for buffer in buffers.iter().map(|it| it.as_raw()) {
            let latest = state.sent.iter_mut().rev().find(|it| it.buffer == buffer);
            if let Some(submission) = latest.filter(|it| it.queued.is_none()) {
                state.queued += 1;
                submission.queued = Some(state.queued);
            }
        }
    });
}

#[cfg(test)]
#[path = "tests/in_flight_history.rs"]
mod tests;
