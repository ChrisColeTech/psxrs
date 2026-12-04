#![allow(clippy::expect_used)]

//! When the executor asks for the draws before a packet to be done, and what guest memory
//! holds at that moment. The renderer here puts every draw off until then.

#[path = "support/constant_stream.rs"]
mod stream;

use gpu::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::GuestAccess;
use stream::{Memory, SLOT, draw_only, operation, publish};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Draw,
    /// Why, with the label's value when it was asked for.
    Finish(Flush, u32),
}

struct Batching<'a> {
    memory: &'a Memory,
    steps: Vec<Step>,
    /// Which draw is refused, counted from 1, and whether finishing fails.
    refused: usize,
    lost: bool,
}

const LABEL: u32 = SLOT as u32 + 4;

impl Renderer for Batching<'_> {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        let draws = self.steps.iter().filter(|step| **step == Step::Draw);
        if draws.count() + 1 == self.refused {
            return Err(Error::Unsupported("a refused draw".to_owned()));
        }
        self.steps.push(Step::Draw);
        Ok(())
    }

    fn finish(&mut self, why: Flush) -> Result<(), Error> {
        let label = self.memory.word(u64::from(LABEL));
        self.steps.push(Step::Finish(why, label));
        match self.lost {
            true => Err(Error::Driver("the device was lost".to_owned())),
            false => Ok(()),
        }
    }
}

fn run(
    packets: &[Vec<u32>],
    constants: &[Vec<u32>],
    (refused, lost): (usize, bool),
) -> (Vec<Step>, Result<(), String>, u32) {
    let memory = Memory::new();
    let mut renderer = Batching {
        memory: &memory,
        steps: Vec::new(),
        refused,
        lost,
    };
    let mut executor = Executor::new().expect("executor");
    let pair = (0x9000, constants.concat());
    let ran = executor.run_pair(&packets.concat(), pair, &memory, &mut renderer);
    let steps = renderer.steps;
    let label = memory.word(u64::from(LABEL));
    (steps, ran.map_err(|error| error.to_string()), label)
}

const FINE: (usize, bool) = (0, false);

/// A packet that says that the draws are done, or that waits, finishes them **before** it
/// does anything: the label still has its old value. So does the end of the buffer.
#[test]
fn draws_are_done_before_anything_says_so() {
    let write = operation(0x37, &[0x500, LABEL, 0, 7]);
    let pipe = |control| operation(0x47, &[0x504, LABEL, control, 9, 0]);
    let says = [
        (pipe(1 << 29), Flush::EndOfPipe, 9),
        // Two words with an interrupt, and an interrupt that writes nothing.
        (pipe(2 << 29 | 2 << 24), Flush::EndOfPipe, 9),
        (pipe(1 << 24), Flush::EndOfPipe, 7),
        (
            operation(0x48, &[0x2f, LABEL, 2 << 29, 9]),
            Flush::EndOfShader,
            9,
        ),
        // A wait on a register (function 0: always met) is never met before the draws.
        (
            operation(0x3c, &[0x0, LABEL, 0, 7, u32::MAX, 10]),
            Flush::Wait,
            7,
        ),
    ];
    for (packet, why, label) in says {
        let shown = format!("{packet:x?}");
        let packets = [write.clone(), draw_only(), draw_only(), packet, draw_only()];
        let (steps, ran, left) = run(&packets, &[], FINE);
        let [draw, said] = [Step::Draw, Step::Finish(why, 7)];
        let end = Step::Finish(Flush::BufferEnd, label);
        assert_eq!(steps, [draw, draw, said, draw, end], "{shown}");
        assert_eq!((ran, left), (Ok(()), label), "{shown}");
    }
}

/// A wait on a memory word that is met when the packet is reached goes on without the draws
/// before it, as the command processor does; one that isn't met yet finishes them first, and
/// is met by what they hold (here, the end-of-pipe write before it).
#[test]
fn a_wait_met_already_leaves_the_draws() {
    let write = operation(0x37, &[0x500, LABEL, 0, 7]);
    let wait = |reference| operation(0x3c, &[0x13, LABEL, 0, reference, u32::MAX, 10]);
    let packets = [write.clone(), draw_only(), wait(7), draw_only()];
    let (steps, ran, _) = run(&packets, &[], FINE);
    let (draw, end) = (Step::Draw, Step::Finish(Flush::BufferEnd, 7));
    assert_eq!(steps, [draw, draw, end], "met: no finish");
    assert_eq!(ran, Ok(()));
    let pipe = operation(0x47, &[0x504, LABEL, 1 << 29, 9, 0]);
    let packets = [write, draw_only(), pipe, draw_only(), wait(9), draw_only()];
    let (steps, ran, left) = run(&packets, &[], FINE);
    let finished = |why| Step::Finish(why, 7);
    let wanted = [draw, finished(Flush::EndOfPipe), draw, draw];
    assert_eq!(
        steps[..4],
        wanted,
        "the end-of-pipe write's finish, then no wait finish"
    );
    assert_eq!((ran, left), (Ok(()), 9));
}

/// Packets that don't say so leave the draws as they are: data writes, DMA, cache events, and
/// the constant engine's dumps and counters.
#[test]
fn other_packets_leave_the_draws() {
    let packets = [
        draw_only(),
        operation(0x37, &[0x500, LABEL, 0, 7]),
        operation(0x50, &[2 << 29, 8, 0, LABEL, 0, 4]),
        operation(0x46, &[0x16 | 7 << 8]),
        operation(0x58, &[0; 6]),
        operation(0x42, &[0]),
        draw_only(),
        operation(0x86, &[0]),
        operation(0x85, &[0]),
        draw_only(),
    ];
    let (steps, ran, _) = run(&packets, &[publish(1)], FINE);
    let (draw, end) = (Step::Draw, Step::Finish(Flush::BufferEnd, 8));
    assert_eq!(steps, [draw, draw, draw, end]);
    assert_eq!(ran, Ok(()));
}

/// A stop, in either stream, finishes the draws before it and nothing after it runs. It is
/// the same stop, unless they can't be finished: then both reasons are there.
#[test]
fn a_stop_finishes_the_draws_before_it() {
    let write = |value| operation(0x37, &[0x500, LABEL, 0, value]);
    let draws = [write(1), draw_only(), draw_only(), write(2), draw_only()];
    let refused = [&draws[..], &[write(3)]].concat();
    let unknown = [draws.to_vec(), vec![operation(0x15, &[1; 4]), write(3)]].concat();
    let (draw, after) = (Step::Draw, Step::Finish(Flush::BufferEnd, 2));
    let (steps, ran, label) = run(&refused, &[], (3, false));
    assert_eq!((steps, label), (vec![draw, draw, after], 2));
    let text = ran.expect_err("a stop");
    assert!(text.ends_with("a refused draw"), "{text}");
    let (steps, ran, label) = run(&unknown, &[], FINE);
    assert_eq!((steps, label), (vec![draw, draw, draw, after], 2));
    assert!(ran.expect_err("a stop").contains("DispatchDirect"));
    // The rest of the constant buffer runs after the draw buffer, and stops there.
    let (steps, ran, _) = run(&draws, &[operation(0x89, &[0])], FINE);
    assert_eq!(steps, [draw, draw, draw, after]);
    assert!(ran.expect_err("a stop").contains("0x89"));

    let (_, ran, _) = run(&refused, &[], (3, true));
    let text = ran.expect_err("a stop");
    assert!(text.contains("a refused draw"), "{text}");
    assert!(text.contains("the device was lost"), "{text}");
    // A failure alone stops where it was found: the label isn't written.
    let label = operation(0x47, &[0x504, LABEL, 1 << 29, 9, 0]);
    let (_, ran, left) = run(&[write(1), draw_only(), label], &[], (0, true));
    assert!(ran.expect_err("a stop").contains("the device was lost"));
    assert_eq!(left, 1);
}
