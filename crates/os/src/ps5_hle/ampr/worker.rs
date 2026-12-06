//! The engine's host worker: it runs the queue heads a command (or a run of reads, `fetch.rs`)
//! at a time, always the highest priority that can go on. A wait whose condition does not hold
//! blocks its queue (later submissions at that priority stay behind it) while the others run,
//! and is looked at again every 100 us, since guest and GPU writes do not notify the engine.
//! At the end, or at the first command that fails (what follows it does not run), `{int32
//! result, uint32 errorOffset}` is written and the submission's waiters go. reference-matched:
//! rps5e `ps5hle/ampr/engine.rs:140-260,295-360` (the loop, the compares, each command).

use std::sync::MutexGuard;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::buffer::Command;
use super::engine::{Queues, Shared};
use super::fetch::{self, Work};
use super::{amm_pool, usage};

const POLL: Duration = Duration::from_micros(100);
/// How many failed commands a run reports.
const FAILURES_SAID: u32 = 16;
pub(super) const FAULT: u64 = 0x8002_000e;

pub(super) fn run(shared: &Shared) {
    let Ok(mut queues) = shared.queues.lock() else {
        return;
    };
    loop {
        let mut pending = false;
        let mut ready = None;
        for (priority, queue) in queues.iter().enumerate() {
            let Some(head) = queue.front() else { continue };
            pending = true;
            let blocked = head
                .commands
                .get(head.next)
                .is_some_and(|(_, command)| !satisfied(shared, command));
            if !blocked {
                ready = Some(priority);
                break;
            }
        }
        let next = match ready {
            Some(priority) => step(shared, queues, priority),
            None if pending => usage::wait_noting(shared, queues, POLL),
            None => shared.wake.wait(queues).ok(),
        };
        let Some(next) = next else { return };
        queues = next;
    }
}

/// Runs the next command of the queue at `priority` with the lock released; the lock again,
/// or None when it is poisoned.
fn step<'a>(
    shared: &'a Shared,
    mut queues: MutexGuard<'a, Queues>,
    priority: usize,
) -> Option<MutexGuard<'a, Queues>> {
    let head = queues.get_mut(priority)?.front_mut()?;
    let work = fetch::take(head, shared.lanes.is_some());
    let (result, id, queued) = (head.result, head.id, head.queued);
    let last = head.next >= head.commands.len();
    drop(queues);
    let (code, error_offset) = match work {
        Work::Reads(reads) => fetch::run(shared, &reads),
        Work::One(Some((offset, command))) => match execute(shared, &command) {
            0 => (0, 0),
            code => {
                report_failure(shared.name(), &command, code);
                (code, offset as u32)
            }
        },
        Work::One(None) => (0, 0),
    };
    let complete = code != 0 || last;
    if complete {
        finish(shared, result, (code as u32, error_offset), id);
        usage::finished(queued);
    }
    let mut queues = shared.queues.lock().ok()?;
    if complete && let Some(queue) = queues.get_mut(priority) {
        queue.pop_front();
    }
    Some(queues)
}

/// A failed command ends its submission, and what follows it (often the write a title polls
/// for) never runs; the title only sees the result record, when it asked for one. The first
/// failures are said on stderr, so a run shows what stopped.
fn report_failure(engine: &str, command: &Command, code: u64) {
    static SAID: AtomicU32 = AtomicU32::new(0);
    if SAID.fetch_add(1, Ordering::Relaxed) < FAILURES_SAID {
        eprintln!("ampr: {engine} submission stopped at {command:?}: {code:#x}");
    }
}

/// A wait's condition (every other command can run).
fn satisfied(shared: &Shared, command: &Command) -> bool {
    let &Command::Wait {
        source,
        value,
        compare: operation,
        counter,
    } = command
    else {
        return true;
    };
    if counter {
        let now = shared.counters[usize::from(source as u8)].load(Ordering::Acquire);
        return compare(u64::from(now), value, operation, 1 << 31);
    }
    let mut word = [0u8; 8];
    // An unreadable address doesn't block: running the wait reports the fault.
    match shared.memory.read(source, &mut word) {
        Ok(()) => compare(u64::from_le_bytes(word), value, operation, 1 << 63),
        Err(_) => true,
    }
}

/// 0 equal, 1 above, 2 below, 3 not equal, 4 at or after (wrapping), 5 greater, 6 less
/// (signed); `sign` is the operand's sign bit.
pub(super) fn compare(value: u64, reference: u64, operation: u8, sign: u64) -> bool {
    match operation {
        0 => value == reference,
        1 => value > reference,
        2 => value < reference,
        3 => value != reference,
        4 => value.wrapping_sub(reference) & sign == 0,
        5 => (value ^ sign) > (reference ^ sign),
        _ => (value ^ sign) < (reference ^ sign),
    }
}

fn execute(shared: &Shared, command: &Command) -> u64 {
    match *command {
        Command::ReadFile {
            file,
            destination,
            size,
            offset,
        } => match shared.reader.lock() {
            Ok(mut reader) => {
                reader.read(shared.memory.as_ref(), file, (destination, size), offset)
            }
            Err(_) => FAULT,
        },
        Command::WriteAddress { address, value } => {
            match shared.memory.write(address, &value.to_le_bytes()) {
                Ok(()) => 0,
                Err(_) => FAULT,
            }
        }
        Command::WriteCounter { index, value } => {
            shared.counters[usize::from(index)].store(value, Ordering::Release);
            usage::wrote(shared.name(), index);
            0
        }
        // A mapping command runs on the AMM engine only; APR refuses it.
        Command::Amm {
            kind,
            address,
            size,
            protection,
        } => match (&shared.amm, shared.amm.as_ref().map(|amm| amm.pool.lock())) {
            (Some(amm), Some(Ok(mut pool))) => super::amm_time::timed(kind, || {
                let command = (kind, address, size);
                amm_pool::execute(&mut pool, amm.mapper.as_ref(), command, protection)
            }),
            (None, _) => amm_pool::INVALID,
            _ => FAULT,
        },
        Command::Wait {
            source, counter, ..
        } => {
            let mut word = [0u8; 8];
            match counter || shared.memory.read(source, &mut word).is_ok() {
                true => 0,
                false => FAULT,
            }
        }
    }
}

fn finish(shared: &Shared, result: u64, (code, error_offset): (u32, u32), id: u32) {
    if result != 0 {
        let mut record = [0u8; 8];
        record[..4].copy_from_slice(&code.to_le_bytes());
        record[4..].copy_from_slice(&error_offset.to_le_bytes());
        let _ = shared.memory.write(result, &record);
    }
    if id == 0 {
        return;
    }
    if let Ok(mut ids) = shared.ids.lock()
        && let Some(done) = ids.1.get_mut(&id)
    {
        *done = true;
    }
    shared.finished.notify_all();
}
