//! Where a PS5 title's buffers spend their time, since they were last taken: for a developer's
//! progress line. Only counting: nothing here decides what is drawn or when.
//!
//! **Parts nest:** a buffer holds its draws, waits, safe-buffer waits and flips; a draw holds
//! the building of its request and the device's work; building holds the lookups of kept
//! modules, the compiles, and the reads of program code, buffers, textures, formatted loads and
//! indices. Each part's time includes the parts inside it. A draw also includes its wait for
//! the renderer's lock, and the device's work includes the renderer's own phases.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::model::gfx10::Command;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Part {
    /// A whole buffer, from `AgcQueue::submit`'s start to its end.
    Buffers,
    /// A draw packet, to its end on the device.
    Draws,
    /// Putting a draw's request together from its registers and guest memory.
    Building,
    /// Translating one program for the device.
    Compiles,
    /// Reading one program's code from guest memory, up to its footer.
    CodeReads,
    /// The device's side of a draw: targets, textures, pipeline, recording, submit and wait.
    Device,
    /// A wait on guest memory (`WAIT_REG_MEM`).
    Waits,
    /// A wait until a display buffer has no flip queued.
    SafeWaits,
    /// A flip packet.
    Flips,
    /// Looking a program's compile input up among the kept modules. One that isn't found is
    /// compiled next.
    Lookups,
    /// Reading the whole of a buffer that a program reads dwords from (its V#'s records).
    BufferReads,
    /// Reading the whole of a texture in guest memory.
    TextureReads,
    /// Reading the bytes a formatted load can reach.
    FetchReads,
    /// Reading a draw's indices.
    IndexReads,
    /// Building a draw's vertex stage: its program, fetch and resources (inside `Building`).
    VertexStages,
    /// Building a draw's pixel stage: its program and resources (inside `Building`).
    PixelStages,
    /// Inside a vertex stage: reading its program's registers and code.
    VertexProgram,
    /// Inside a vertex stage: planning its formatted loads.
    VertexFetch,
    /// Inside a vertex stage: its module, looked up or compiled.
    VertexCompile,
    /// Inside a vertex stage: its bound resources (buffers, textures, loads).
    VertexBound,
    /// Inside a vertex stage: relinking its SPIR-V into set 0.
    VertexRelink,
    /// Inside a vertex stage: a rectangle list's geometry module.
    VertexGeometry,
    /// Inside the fetch plan: decoding the program's loads (`shader::fetch_plan`).
    FetchDecode,
}

const PARTS: usize = 23;

/// How many of one part there were, their time, and the guest bytes they read (0 for a part
/// that isn't a read).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Spent {
    pub count: u64,
    pub time: Duration,
    pub bytes: u64,
}

/// Each part, in the order of `Part`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Gfx10Times {
    pub buffers: Spent,
    pub draws: Spent,
    pub building: Spent,
    pub compiles: Spent,
    pub code_reads: Spent,
    pub device: Spent,
    pub waits: Spent,
    pub safe_waits: Spent,
    pub flips: Spent,
    pub lookups: Spent,
    pub buffer_reads: Spent,
    pub texture_reads: Spent,
    pub fetch_reads: Spent,
    pub index_reads: Spent,
    pub vertex_stages: Spent,
    pub pixel_stages: Spent,
    /// The parts of a vertex stage, in `Part`'s order.
    pub vertex_parts: [Spent; 7],
}

/// Each part's count, nanoseconds and bytes.
struct Totals([[AtomicU64; 3]; PARTS]);

impl Totals {
    const fn new() -> Self {
        Self([const { [const { AtomicU64::new(0) }; 3] }; PARTS])
    }

    fn add(&self, part: Part, took: Duration, read: u64) {
        let [count, nanoseconds, bytes] = &self.0[part as usize];
        count.fetch_add(1, Ordering::Relaxed);
        nanoseconds.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
        bytes.fetch_add(read, Ordering::Relaxed);
    }

    fn take(&self) -> Gfx10Times {
        let [
            buffers,
            draws,
            building,
            compiles,
            code_reads,
            device,
            waits,
            safe_waits,
            flips,
            lookups,
            buffer_reads,
            texture_reads,
            fetch_reads,
            index_reads,
            vertex_stages,
            pixel_stages,
            vertex_parts @ ..,
        ] = self.0.each_ref().map(|[count, nanoseconds, bytes]| Spent {
            count: count.swap(0, Ordering::Relaxed),
            time: Duration::from_nanos(nanoseconds.swap(0, Ordering::Relaxed)),
            bytes: bytes.swap(0, Ordering::Relaxed),
        });
        Gfx10Times {
            buffers,
            draws,
            building,
            compiles,
            code_reads,
            device,
            waits,
            safe_waits,
            flips,
            lookups,
            buffer_reads,
            texture_reads,
            fetch_reads,
            index_reads,
            vertex_stages,
            pixel_stages,
            vertex_parts,
        }
    }
}

static TOTALS: Totals = Totals::new();

/// Does `work` and adds its time to `part`.
pub(crate) fn timed<T>(part: Part, work: impl FnOnce() -> T) -> T {
    read(part, 0, work)
}

/// Does `work`, which reads `bytes` bytes of guest memory, and adds its time and bytes to
/// `part`.
pub(crate) fn read<T>(part: Part, bytes: u64, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = work();
    TOTALS.add(part, start.elapsed(), bytes);
    result
}

/// The part a command's own time is counted in; `None` for one that isn't counted alone.
pub(crate) fn part(command: &Command<'_>) -> Option<Part> {
    match command {
        Command::Draw { .. } | Command::DrawListed { .. } | Command::DrawIndirect { .. } => {
            Some(Part::Draws)
        }
        Command::Wait { .. } => Some(Part::Waits),
        Command::WaitSafe { .. } => Some(Part::SafeWaits),
        Command::Flip { .. } => Some(Part::Flips),
        _ => None,
    }
}

/// Each part's count and time since the last call.
pub fn take_gfx10_times() -> Gfx10Times {
    TOTALS.take()
}

#[cfg(test)]
#[path = "tests/gfx10_times.rs"]
mod tests;
