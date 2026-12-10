//! What is told apart: reads, timers, the points in a stream, and texture compares. Each
//! list of names is in its enum's order.

/// What a draw's read is for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Kind {
    Textures,
    Streams,
    Indices,
    /// Constant and storage buffers: a module reads both the same way.
    Buffers,
    /// Descriptors, draw words and the pointers to them. What a program's load needs of them
    /// is read in the programs phase, and the rest in the reads phase.
    Descriptors,
}

pub(super) const KINDS: [&str; 5] = ["textures", "streams", "indices", "buffers", "descriptors"];

/// A timer outside the phases. Its time is its own: timers inside it are left out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Span {
    /// Reading command buffers.
    CommandReads,
    /// Running a draw buffer and its constant buffer: mostly parsing and register writes.
    Packets,
    /// Draw packets, outside the renderer's phases and the next two.
    Draws,
    /// The device's draw outside its phases: descriptor set-up, and finding or making targets.
    DeviceSetup,
    /// Freeing a draw's data.
    Frees,
    /// Every DMA packet, also the ones that only write registers.
    Dma,
    DataWrites,
    /// End-of-pipe and end-of-shader packets.
    Fences,
    /// Waits on memory or a register, with their sleeps.
    MemoryWaits,
    ConstantEngine,
    /// Asking the write watch about a texture's or a stream's range (READS.md (g)).
    Looks,
    /// Handing a stream's kept bytes to a draw, for a use the watch skipped (READS.md (g)).
    KeptStreams,
    /// Finding an indexed draw's least and greatest index (`vertex_range`).
    IndexRange,
    /// Turning an integer stream into words (`attributes`).
    StreamWords,
    /// A texture's key, view and byte count from its T#, before its look (`bound`).
    TextureSetup,
    /// Taking a buffer for a read from the pool.
    PoolTakes,
    /// A command buffer's end: waiting for its sent batches and applying their end-of-pipe
    /// writes before the submit returns (`executor/renderer.rs::finished`).
    BufferEndWaits,
    /// Waiting for a pending end-of-pipe write that a packet's own read or write overlaps
    /// (`executor/deferred.rs::before`).
    OverlapWaits,
    /// Checking that a PS4 draw's programs and fetch shader are as kept (`renderer/sources.rs`).
    ProgramChecks,
    /// A PS4 draw's look at one range by itself, when its draw's batched look had no answer
    /// for exactly that range and stamp (cut 1, `renderer/look_batch.rs`). Counted as a look.
    LoneLooks,
    /// A PS4 program's look, before its code is used (`renderer/sources.rs`). Counted as a look.
    ProgramLooks,
    /// Finishing every draw so far, and the end-of-pipe writes they hold, before a PS4 wait
    /// packet (`executor/operation.rs`).
    WaitFlushes,
    /// A PS4 wait packet's sleeps while its value isn't met yet (`executor/memory.rs`).
    WaitSleeps,
    /// A PS4 draw's first pass, without its batched look (`renderer/draw_looks.rs`).
    FirstPasses,
    /// A PS4 draw's indices, vertex streams, and each stage's bindings, without the timers
    /// inside them: what is left of the reads phase is the request's own building.
    Indices,
    Streams,
    Bindings,
    /// A PS4 draw's descriptor words, read for both of its passes (`renderer/draw_words.rs`).
    DescriptorWords,
    /// Asking the device for a texture's kept image (`renderer/draw_looks.rs`).
    KeptLookups,
    WaveSettles, // the wave-model dispatches put off, submitted and waited for (`wave_batch.rs`)
}

pub(super) const SPANS: [&str; 30] = [
    "command reads",
    "packet runs",
    "draw packets",
    "device set-ups",
    "frees",
    "DMA",
    "data writes",
    "fences",
    "memory waits",
    "constant engine",
    "watch looks",
    "kept streams",
    "index ranges",
    "stream words",
    "texture set-ups",
    "pool takes",
    "buffer-end waits",
    "overlap waits",
    "program checks",
    "lone looks",
    "program looks",
    "wait flushes",
    "wait sleeps",
    "first passes",
    "indices",
    "streams",
    "bindings",
    "descriptor words",
    "kept lookups",
    "wave settles",
];

/// What may come between two reads of one place. **This only counts them. It isn't a rule for
/// when a read may be kept.**
#[derive(Clone, Copy)]
pub(super) enum Point {
    /// A wait on memory or a register.
    Wait,
    /// An end-of-pipe or end-of-shader packet of any form.
    Fence,
    /// A fence's write to memory.
    Label,
    /// A fence that raises the interrupt.
    Interrupt,
    DataWrite,
    /// A DMA write to memory.
    Dma,
    /// A constant-engine dump.
    Dump,
    /// A write by anything else.
    OtherWrite,
    /// `ACQUIRE_MEM`.
    Cache,
    /// `EVENT_WRITE`: cache flushes, and state events.
    Event,
    /// `PFP_SYNC_ME`.
    Sync,
    /// The start of a draw buffer.
    Buffer,
}

pub(super) const POINTS: [&str; 12] = [
    "waits",
    "fences",
    "labels",
    "interrupts",
    "data writes",
    "DMA writes",
    "dumps",
    "other writes",
    "acquires",
    "events",
    "syncs",
    "buffer starts",
];

/// What a write in this timer is.
pub(super) fn write_point(span: Option<Span>) -> Point {
    match span {
        Some(Span::Fences) => Point::Label,
        Some(Span::DataWrites) => Point::DataWrite,
        Some(Span::Dma) => Point::Dma,
        Some(Span::ConstantEngine) => Point::Dump,
        _ => Point::OtherWrite,
    }
}

/// The first of `POINTS` are waits, fences and what fences do; all of them end a repeat in
/// both of the output's figures.
pub(super) const FENCES_AND_WAITS: usize = 4;

/// How a texture's bytes compared with the ones its kept image was made from.
#[derive(Clone, Copy)]
pub(crate) enum Compared {
    Same,
    Changed,
    /// There was no image: the texture is new, or its image had to go.
    NotKept,
}

impl Compared {
    /// Not the same: `kept` is whether there was an image.
    pub fn different(kept: bool) -> Self {
        if kept { Self::Changed } else { Self::NotKept }
    }
}

/// A read's kind and its exact range: address and length.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Place(pub Kind, pub u64, pub u64);

/// Whether two ranges (address and length) share a byte.
pub(super) fn overlap(one: (u64, u64), other: (u64, u64)) -> bool {
    let shared = one.0.max(other.0);
    shared < one.0.saturating_add(one.1) && shared < other.0.saturating_add(other.1)
}
