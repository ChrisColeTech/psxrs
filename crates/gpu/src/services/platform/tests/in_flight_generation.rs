use super::{Attempt, Generation, Handle, Recording, State, vk};
use crate::services::platform::in_flight::{Submission, report};

fn joined() -> (State, [vk::CommandBuffer; 2], Attempt) {
    let mut state = State::default();
    let buffers = [
        vk::CommandBuffer::from_raw(1),
        vk::CommandBuffer::from_raw(2),
    ];
    for buffer in buffers {
        let number = buffer.as_raw();
        let serial = number + 10;
        let mut recording = Recording::default();
        recording.arm(Some(Generation::new(number + 4, serial)));
        state.sent.push_back(Submission {
            number,
            queued: None,
            buffer: number,
            recording,
            done: None,
        });
    }
    let attempt = Attempt {
        timeline: 9,
        before: 1,
        after: 3,
        chained: false,
        early: false,
        fence: 6,
        failure: None,
    };
    state.attempted(&buffers, attempt);
    (state, buffers, attempt)
}

#[test]
fn joined_signal_names_the_physical_generation_without_claiming_a_local_wait() {
    let (mut state, buffers, attempt) = joined();
    let proof = state.group(&buffers, attempt).unwrap();
    proof.note(11, "stale signal");
    assert_eq!(proof.result(), "unobserved");
    proof.note(12, "signal observed");
    for item in &mut state.sent {
        item.queued = Some(item.number);
    }
    let text = report::text(&state);
    assert!(text.contains("fence 0x5/11: unobserved"));
    assert!(text.contains("group fence 0x6/12: signal observed"));
    assert!(!text.contains("stale signal"));
}

#[test]
fn empty_recovery_cannot_confirm_rejected_work_even_when_the_fence_signals() {
    for code in [0, -4] {
        let (mut state, buffers, attempt) = joined();
        state.failed(&buffers, vk::Result::ERROR_DEVICE_LOST);
        state.replaced((9, 2, 3), 6, code);
        assert!(!report::text(&state).contains("empty replacement"));
        state.replaced((9, 1, 3), 6, code);
        if code == 0 {
            state
                .group(&buffers, attempt)
                .unwrap()
                .note(12, "signal observed");
        }
        let text = report::text(&state);
        let recovered = format!("empty replacement VkResult {code}; original not proved");
        assert_eq!(text.matches(&recovered).count(), 2);
        assert_eq!(text.matches("queue unconfirmed").count(), 2);
        assert_eq!(text.matches("failure Some(-4)").count(), 2);
        assert!(state.sent.iter().all(|it| it.queued.is_none()));
    }
}
