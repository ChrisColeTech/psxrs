#![allow(clippy::expect_used)]

//! End-of-pipe writes wait for their draws without the stream waiting at the packet: the
//! renderer here leaves sent draws running until something waits for them, and each step
//! records the label's value when it was taken.

#[path = "support/constant_stream.rs"]
mod stream;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gpu::{Draw, DrawsDone, Error, Executor, Flush, Registers, Renderer};
use os::GuestAccess;
use stream::{Memory, SLOT, draw_only, operation};

const LABEL: u32 = SLOT as u32 + 4;
/// Another word, which no end of pipe writes.
const OTHER: u32 = SLOT as u32 + 0x40;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Draw,
    /// Why, with the label's value when it was asked for.
    Send(Flush, u32),
    Finish(Flush, u32),
}

/// Sent draws, running until they are waited for or finished.
#[derive(Default)]
struct Running {
    running: AtomicBool,
    waits: AtomicUsize,
}

impl DrawsDone for Running {
    fn idle(&self) -> bool {
        !self.running.load(Ordering::SeqCst)
    }

    fn wait(&self) -> Result<(), Error> {
        self.waits.fetch_add(1, Ordering::SeqCst);
        self.running.store(false, Ordering::SeqCst);
        Ok(())
    }
}

struct Sending<'a> {
    memory: &'a Memory,
    steps: Vec<Step>,
    running: Arc<Running>,
    /// Whether finishing fails.
    lost: bool,
}

impl Renderer for Sending<'_> {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        self.steps.push(Step::Draw);
        Ok(())
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.steps
            .push(Step::Finish(why, self.memory.word(u64::from(LABEL))));
        if self.lost {
            return Err(Error::Driver("the device was lost".to_owned()));
        }
        self.running.running.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn send(&mut self, why: Flush) -> Result<(), Error> {
        self.steps
            .push(Step::Send(why, self.memory.word(u64::from(LABEL))));
        // Only draws since the last send or finish start running.
        let drawn = self
            .steps
            .iter()
            .rev()
            .skip(1)
            .take_while(|it| **it == Step::Draw);
        if drawn.count() > 0 {
            self.running.running.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    fn drawing(&self) -> Option<Arc<dyn DrawsDone>> {
        Some(Arc::clone(&self.running) as Arc<dyn DrawsDone>)
    }
}

struct Ran {
    steps: Vec<Step>,
    ran: Result<(), String>,
    memory: Memory,
    waits: usize,
}

fn run(packets: &[Vec<u32>], lost: bool) -> Ran {
    let memory = Memory::new();
    memory.put(u64::from(LABEL), &[7]);
    let running = Arc::new(Running::default());
    let mut renderer = Sending {
        memory: &memory,
        steps: Vec::new(),
        running: Arc::clone(&running),
        lost,
    };
    let mut executor = Executor::new().expect("executor");
    let ran = executor.run(&packets.concat(), &memory, &mut renderer);
    let (steps, waits) = (renderer.steps, running.waits.load(Ordering::SeqCst));
    let ran = ran.map_err(|error| error.to_string());
    Ran {
        steps,
        ran,
        memory,
        waits,
    }
}

fn end_of_pipe(value: u32) -> Vec<u32> {
    operation(0x47, &[0x504, LABEL, 1 << 29, value, 0])
}

const DRAW: Step = Step::Draw;

/// The write isn't made at its packet, nor while later draws are recorded, but once the
/// buffer's draws are finished; nothing waited for the sent draws on the way.
#[test]
fn an_end_of_pipe_write_waits_for_its_draws() {
    let packets = [draw_only(), end_of_pipe(9), draw_only()];
    let ran = run(&packets, false);
    let sent = Step::Send(Flush::EndOfPipe, 7);
    let end = Step::Finish(Flush::BufferEnd, 7);
    assert_eq!(ran.steps, [DRAW, sent, DRAW, end]);
    assert_eq!((ran.ran, ran.memory.word(u64::from(LABEL))), (Ok(()), 9));
    assert_eq!(ran.waits, 0);
}

/// A wait finishes the draws first, and then sees the write: it is met at once.
#[test]
fn a_wait_sees_the_write() {
    let wait = operation(0x3c, &[0x13, LABEL, 0, 9, u32::MAX, 10]);
    let ran = run(&[draw_only(), end_of_pipe(9), wait, draw_only()], false);
    let [sent, waited] = [
        Step::Send(Flush::EndOfPipe, 7),
        Step::Finish(Flush::Wait, 7),
    ];
    let end = Step::Finish(Flush::BufferEnd, 9);
    assert_eq!(ran.steps, [DRAW, sent, waited, DRAW, end]);
    assert_eq!(ran.ran, Ok(()));
}

/// A read of the label waits for the draws and sees the write; a data write to it comes
/// after the write, as in the stream; writes elsewhere wait for nothing.
#[test]
fn the_stream_reads_and_writes_after_the_queued_write() {
    let copy = operation(0x50, &[0, LABEL, 0, OTHER, 0, 4]);
    let ran = run(&[draw_only(), end_of_pipe(9), copy], false);
    assert_eq!((ran.waits, ran.memory.word(u64::from(OTHER))), (1, 9));
    let rewrite = operation(0x37, &[0x500, LABEL, 0, 5]);
    let ran = run(&[draw_only(), end_of_pipe(9), rewrite], false);
    assert_eq!((ran.waits, ran.memory.word(u64::from(LABEL))), (1, 5));
    let elsewhere = operation(0x37, &[0x500, OTHER, 0, 5]);
    let ran = run(&[draw_only(), end_of_pipe(9), elsewhere], false);
    assert_eq!(ran.waits, 0);
    assert_eq!(ran.memory.word(u64::from(LABEL)), 9);
}

/// Queued writes are made in their packets' order.
#[test]
fn queued_writes_are_made_in_order() {
    let packets = [draw_only(), end_of_pipe(9), draw_only(), end_of_pipe(10)];
    let ran = run(&packets, false);
    let sends = [Step::Send(Flush::EndOfPipe, 7); 2];
    let end = Step::Finish(Flush::BufferEnd, 7);
    assert_eq!(ran.steps, [DRAW, sends[0], DRAW, sends[1], end]);
    assert_eq!(ran.memory.word(u64::from(LABEL)), 10);
}

/// With nothing left running, the write is made at its packet.
#[test]
fn with_nothing_running_the_write_is_made_at_once() {
    let ran = run(&[end_of_pipe(9), draw_only()], false);
    assert_eq!(ran.steps[2], Step::Finish(Flush::BufferEnd, 9));
}

/// Draws that can't be finished make no queued write.
#[test]
fn a_failed_finish_makes_no_queued_write() {
    let ran = run(&[draw_only(), end_of_pipe(9), draw_only()], true);
    assert!(ran.ran.expect_err("lost").contains("the device was lost"));
    assert_eq!(ran.memory.word(u64::from(LABEL)), 7);
}
