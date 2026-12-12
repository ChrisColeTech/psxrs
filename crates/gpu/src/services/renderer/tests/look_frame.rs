//! One look per texture range a frame (`look_frame.rs`, `docs/waves/BIND-FL.md` item 2): a
//! use takes a kept answer only while the range's armed value is the one from before and after
//! its look, in the same frame; a CPU write between two draws of one frame moves the value, so
//! the second draw looks again and sees it.

use std::sync::Mutex;

use os::watch::{Armed, Stamp, Watched};
use os::{GuestAccess, RegistryError};

use super::{FrameLooks, holds};

/// Memory whose one range is armed while `armed` holds, with `writes` as its value.
#[derive(Default)]
struct Memory {
    armed: Mutex<bool>,
    writes: Mutex<u64>,
}

impl Memory {
    /// A look arms the range.
    fn arm(&self) {
        *self.armed.lock().unwrap() = true;
    }
    /// A CPU write: its fault disarms the range and moves the value.
    fn write(&self) {
        *self.armed.lock().unwrap() = false;
        *self.writes.lock().unwrap() += 1;
    }
}

impl GuestAccess for Memory {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        unreachable!("not read")
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!("not written")
    }
    fn armed_writes(&self, _: u64, _: u64) -> Option<Armed> {
        let armed = *self.armed.lock().unwrap();
        armed.then(|| Armed {
            writes: *self.writes.lock().unwrap(),
            layout: 0,
        })
    }
}

const LOOK: (u64, u64, Option<Stamp>) = (
    0x10_0000,
    0x4000,
    Some(Stamp {
        epoch: 3,
        layout: 0,
    }),
);

fn answer(epoch: u64, unchanged: bool) -> Watched {
    Watched {
        stamp: Some(Stamp { epoch, layout: 0 }),
        unchanged,
    }
}

/// One draw's texture use in `frame`: the kept answer, or the look's `answer` kept after it.
fn draw(frames: &mut FrameLooks, memory: &Memory, frame: u64, looked: Watched) -> Option<Watched> {
    frames.begin(frame);
    let kept = frames.take(memory, LOOK);
    if kept.is_none() {
        memory.arm();
        frames.answered(memory, &vec![(LOOK, looked)]);
    }
    kept
}

#[test]
fn an_unchanged_armed_texture_is_looked_at_once_a_frame() {
    let (mut frames, memory) = (FrameLooks::default(), Memory::default());
    // Never armed: looked at, and not kept (no value from before its look).
    assert_eq!(draw(&mut frames, &memory, 1, answer(9, true)), None);
    // Armed now: looked at, and kept.
    assert_eq!(draw(&mut frames, &memory, 1, answer(10, true)), None);
    assert_eq!(frames.counts(), (0, 1));
    for _ in 0..3 {
        let kept = draw(&mut frames, &memory, 1, answer(99, true));
        assert_eq!(
            kept,
            Some(answer(10, true)),
            "the look's own answer, with no look"
        );
    }
    assert_eq!(frames.counts(), (3, 1));
    // The next frame looks again.
    assert_eq!(draw(&mut frames, &memory, 2, answer(11, true)), None);
    assert_eq!(
        draw(&mut frames, &memory, 2, answer(99, true)),
        Some(answer(11, true))
    );
}

#[test]
fn a_cpu_write_between_two_draws_of_one_frame_is_seen_by_the_second() {
    let (mut frames, memory) = (FrameLooks::default(), Memory::default());
    memory.arm();
    assert_eq!(draw(&mut frames, &memory, 1, answer(10, true)), None);
    assert_eq!(
        draw(&mut frames, &memory, 1, answer(99, true)),
        Some(answer(10, true))
    );
    memory.write();
    // The second draw looks again, and its look sees the write.
    assert_eq!(draw(&mut frames, &memory, 1, answer(12, false)), None);
    // A write that faults and is armed again by another look still moved the value.
    memory.arm();
    assert_eq!(draw(&mut frames, &memory, 1, answer(13, true)), None);
    memory.write();
    memory.arm();
    assert_eq!(draw(&mut frames, &memory, 1, answer(14, true)), None);
}

#[test]
fn a_changed_answer_holds_only_from_its_own_stamp_and_a_write_during_the_look_ends_it() {
    let (mut frames, memory) = (FrameLooks::default(), Memory::default());
    memory.arm();
    assert_eq!(draw(&mut frames, &memory, 1, answer(10, false)), None);
    let next = draw(&mut frames, &memory, 1, answer(11, true));
    assert_eq!(
        next, None,
        "changed since epoch 3: a use since 3 looks again"
    );
    // Since the look's own stamp (the kept bytes read after it), nothing was written.
    frames.begin(1);
    let since_look = (
        LOOK.0,
        LOOK.1,
        Some(Stamp {
            epoch: 11,
            layout: 0,
        }),
    );
    assert_eq!(frames.take(&memory, since_look), Some(answer(11, true)));
    // A write between the value before the look and the one after it.
    frames.begin(1);
    let look = (0x20_0000, 0x4000, None);
    assert_eq!(frames.take(&memory, look), None);
    memory.write();
    memory.arm();
    frames.answered(&memory, &vec![(look, answer(12, true))]);
    frames.begin(1);
    assert_eq!(
        frames.take(&memory, look),
        None,
        "written during its look: not kept"
    );
}

/// `holds`: what a look since `wanted` would say, when nothing was written since before a look
/// since `since` that answered.
#[test]
fn a_kept_answer_holds_since_its_stamp_or_its_unchanged_start_and_nothing_else() {
    let at = |epoch, layout| Some(Stamp { epoch, layout });
    let unchanged = Watched {
        stamp: at(10, 1),
        unchanged: true,
    };
    let changed = Watched {
        stamp: at(10, 1),
        unchanged: false,
    };
    let read = Watched {
        stamp: at(10, 1),
        unchanged: false,
    };
    let same = Some(unchanged);
    assert_eq!(
        holds(at(4, 1), unchanged, at(4, 1)),
        same,
        "the look's own since"
    );
    assert_eq!(
        holds(at(4, 1), unchanged, at(7, 1)),
        same,
        "since later than its start"
    );
    assert_eq!(
        holds(at(4, 1), unchanged, at(10, 1)),
        same,
        "since its stamp"
    );
    assert_eq!(
        holds(at(4, 1), unchanged, at(12, 1)),
        same,
        "since a later stamp"
    );
    assert_eq!(
        holds(at(4, 1), unchanged, at(3, 1)),
        None,
        "since before its start"
    );
    assert_eq!(holds(at(4, 1), unchanged, at(7, 2)), None, "another layout");
    assert_eq!(
        holds(at(4, 1), changed, at(7, 1)),
        None,
        "changed before its stamp"
    );
    assert_eq!(
        holds(at(4, 1), changed, at(10, 1)),
        same,
        "but not since it"
    );
    assert_eq!(holds(None, changed, at(10, 2)), None);
    assert_eq!(
        holds(at(4, 1), unchanged, None),
        Some(read),
        "since nothing: read"
    );
    let unknown = Watched {
        stamp: None,
        unchanged: false,
    };
    assert_eq!(
        holds(None, unknown, at(10, 1)),
        None,
        "no stamp: a look decides"
    );
}
