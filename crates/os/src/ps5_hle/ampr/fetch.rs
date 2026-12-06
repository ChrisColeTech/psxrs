//! A submission's run of reads: the `ReadFile`s that follow each other with no other command
//! between them (a wait, a write or a counter after them still sees every one done). They
//! are fetched at once on the read lanes (`lanes.rs`), then put into guest memory in command
//! order, stopping at the first that fails exactly as one read at a time does: what comes
//! after a failed read is fetched but never written.

use super::buffer::Command;
use super::engine::{Shared, Submission};
use super::lanes::{LANES, Read};
use super::read_order;
use super::worker::FAULT;

/// The most bytes a run holds; a read past `reads.rs`'s chunk goes alone, one at a time.
const RUN_BYTES: u64 = 64 << 20;
const ALONE: u64 = 4 << 20;
const NOT_FOUND: u64 = 0x8002_0002;

/// What the worker runs next of a head.
pub(super) enum Work {
    One(Option<(u64, Command)>),
    /// Each read's offset in its buffer, its destination, and the read.
    Reads(Vec<(u64, u64, Read)>),
}

/// Takes the head's next command, or its run of reads when the engine has lanes, and moves
/// the head past it.
pub(super) fn take(head: &mut Submission, lanes: bool) -> Work {
    let mut reads = Vec::new();
    let mut bytes = 0;
    for &(offset, command) in head.commands.iter().skip(head.next).take(LANES * 2) {
        let Command::ReadFile {
            file,
            destination,
            size,
            offset: from,
        } = command
        else {
            break;
        };
        if !lanes || size > ALONE || bytes + size > RUN_BYTES {
            break;
        }
        bytes += size;
        reads.push((offset, destination, (file, from, size)));
    }
    if reads.len() < 2 {
        let command = head.commands.get(head.next).copied();
        head.next += usize::from(command.is_some());
        return Work::One(command);
    }
    head.next += reads.len();
    Work::Reads(reads)
}

/// Fetches the run and writes it in order: (0, 0), or the first failure's code and offset.
pub(super) fn run(shared: &Shared, reads: &[(u64, u64, Read)]) -> (u64, u32) {
    let start = std::time::Instant::now();
    let wanted: Vec<Read> = reads.iter().map(|&(_, _, read)| read).collect();
    let Some(fetched) = shared.lanes.as_ref().and_then(|lanes| lanes.fetch(&wanted)) else {
        return one_at_a_time(shared, reads);
    };
    read_order::ran(reads.len(), start.elapsed());
    // Each read's time is its own time in the host file: they overlapped (the run's wall time
    // is `read_order`'s).
    for (&(offset, destination, read), fetched) in reads.iter().zip(fetched) {
        let Some(bytes) = fetched.bytes else {
            return (NOT_FOUND, offset as u32);
        };
        if shared.memory.write(destination, &bytes).is_err() {
            return (FAULT, offset as u32);
        }
        read_order::placed(read.0, read.1, read.2);
        super::usage::read(read, fetched.in_file, fetched.in_file);
    }
    (0, 0)
}

/// Without lanes: each read through the engine's reader, in order.
fn one_at_a_time(shared: &Shared, reads: &[(u64, u64, Read)]) -> (u64, u32) {
    for &(offset, destination, (file, from, size)) in reads {
        let code = match shared.reader.lock() {
            Ok(mut reader) => reader.read(shared.memory.as_ref(), file, (destination, size), from),
            Err(_) => FAULT,
        };
        if code != 0 {
            return (code, offset as u32);
        }
    }
    (0, 0)
}
