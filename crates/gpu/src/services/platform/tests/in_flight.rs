use std::sync::Arc;

use super::report::text;
use super::{Binding, Recording, State, Submission, Work};
use crate::model::Error;
use crate::services::completion::{Completion, Done};

struct Fixed(bool);

impl Completion for Fixed {
    fn wait(&self, _: u64) -> Result<(), Error> {
        Ok(())
    }
    fn is_done(&self, _: u64) -> bool {
        self.0
    }
}

fn wave(program: u64) -> Binding {
    Binding {
        work: Work::Wave,
        pipeline: 0x10,
        key: 0xabc,
        program,
        groups: [9, 1, 1],
    }
}

#[test]
fn the_same_binding_in_a_row_is_counted_not_kept_again() {
    let mut recording = Recording::default();
    for program in [0x929b_8015, 0x929b_8015, 0x929b_8015, 0x1] {
        recording.add(wave(program));
    }
    assert_eq!(recording.total, 4);
    let times: Vec<u32> = recording.bindings.iter().map(|it| it.1).collect();
    assert_eq!(times, [3, 1]);
}

#[test]
fn the_report_names_each_submission_its_state_and_its_programs() {
    let mut state = State::default();
    state.modules.insert(0x20, [0x11, 0x22]);
    let mut first = Recording::default();
    first.add(wave(0x929b_8015));
    state.bind(
        0x102,
        Binding {
            work: Work::Draw,
            pipeline: 0x20,
            key: 0,
            program: 0,
            groups: [72, 1, 0],
        },
    );
    let second = state.open.remove(&0x102).unwrap();
    let held = (1, None, first, false);
    for (number, queued, recording, done) in [held, (2, Some(7), second, true)] {
        let done = Done::new(Arc::new(Fixed(done)), 0);
        let buffer = 0x100 + number;
        let submission = Submission {
            number,
            queued,
            buffer,
            recording,
            done: Some(done),
        };
        state.sent.push_back(submission);
    }
    // The pipeline handle was recycled before the asynchronous report took its lock.
    state.modules.insert(0x20, [0x33, 0x44]);
    let report = text(&state);
    let queued = "submission 2, queue 7 (command buffer 0x102): ready or failed, 1 bindings";
    let held = "submission 1, queue unconfirmed (command buffer 0x101): not observed ready";
    let (Some(first), Some(second)) = (report.find(queued), report.find(held)) else {
        panic!("both submissions named: {report}");
    };
    assert!(first < second, "the queue's order first: {report}");
    assert!(report.contains(
        "wave key 0000000000000abc program 00000000929b8015 groups [9, 1, 1] pipeline 0x10 x1"
    ));
    assert!(report.contains(
        "draw pipeline 0x20 vertex module 0000000000000011 pixel module 0000000000000022 \
         count 72 instances 1 x1"
    ));
}
