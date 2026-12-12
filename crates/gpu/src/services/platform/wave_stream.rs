//! The wave-model runs in the stream (docs/waves/W3.md §3): dispatches are recorded into the
//! open run's command buffer, each with its params in the run's window of one ring (a dynamic
//! offset); `send` submits the run with no wait, and `retire` waits for every run sent, reads
//! the status they reported (flags, written pages) and tells the write watch. The status is
//! shared by the runs of one stretch between retirements, so its flags and its page log are
//! theirs together. At most `RUNS` runs are owned; the next one waits for the others. Each run
//! opens and closes with a barrier over the whole queue, so the stream's order with the draw
//! batches is the order of their submissions, with no wait on the host.

use std::sync::Arc;

use ash::vk;
use shader::wave_layout::{PARAM_WORDS, STATUS_WORDS};

use super::context::Context;
use super::resources::{Commands, HostBuffer};
use crate::model::Error;

#[path = "wave_stream_retire.rs"]
mod retire;
pub(super) use retire::checking;
#[path = "wave_stream_writes.rs"]
mod writes;
pub(crate) use writes::Writes;

/// The most dispatches one run holds.
pub(super) const SLOTS: u64 = 256;
/// The most runs owned at once: the open one and those sent. A run is sent at each batch's
/// end, and First Light's pier has 27 batches a frame: with four runs the recording thread
/// stopped for the oldest more than four times a frame (docs/waves/FPS-FL.md step 12).
pub(super) const RUNS: u64 = 16;

/// One run's command buffer and its window of the params ring.
struct Run {
    commands: Commands,
    window: u64,
}

pub(crate) struct WaveStream {
    context: Arc<Context>,
    pub ring: HostBuffer,
    stride: u64,
    pub status: HostBuffer,
    /// The open run, and whether its command buffer is recording.
    open: Option<(Run, bool)>,
    /// Dispatches recorded in the open run.
    pub queued: u64,
    sent: Vec<Run>,
    /// The last run sent: its proof says every run sent so far has ended (`queue.rs`).
    pub last: Option<crate::services::completion::Done>,
    spare: Vec<Run>,
    made: u64,
    /// What every run since the last retirement may write, and their labels and copies.
    pub writes: Writes,
    /// Every imported range, for a page log that overflowed.
    pub imported: Vec<(u64, u64)>,
    runs: u64,
    /// How many retirements there have been: a set recorded after the last one may be in use.
    pub retired: u64,
    /// The programs recorded since the last retirement, for `retire::checking`.
    pub checked: Vec<u64>,
    /// Views, uploads and samplers a deferred image dispatch still names. Dropped only
    /// after the runs that use them have been waited for (`retire`).
    pending: Vec<Box<dyn Send>>,
    /// Draws the next run follows on the queue (FLWIN-REF R4, `wave_flight.rs` `follow`).
    pub after: Option<crate::services::completion::Done>,
}

impl WaveStream {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let align = (context.properties.limits).min_storage_buffer_offset_alignment;
        let stride = (u64::from(PARAM_WORDS) * 4).div_ceil(align.max(1)) * align.max(1);
        let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let ring = HostBuffer::create(context, stride * SLOTS * RUNS, storage)?;
        let status_bytes = u64::from(STATUS_WORDS) * 4;
        let mut status = HostBuffer::create(context, status_bytes, storage)?;
        status.bytes_mut().fill(0);
        Ok(Self {
            context: Arc::clone(context),
            ring,
            stride,
            status,
            open: None,
            queued: 0,
            sent: Vec::new(),
            last: None,
            spare: Vec::new(),
            made: 0,
            writes: Writes::default(),
            imported: Vec::new(),
            runs: 0,
            retired: 0,
            checked: Vec::new(),
            pending: Vec::new(),
            after: None,
        })
    }

    /// Holds `keep` until the next retirement has waited for the runs in flight.
    pub fn retain(&mut self, keep: Box<dyn Send>) {
        self.pending.push(keep);
    }

    /// A label or a copy still belongs on the queue: the open run holds dispatches, or a
    /// run was sent and not waited for. The next run's submit waits for that one.
    pub fn follows(&self) -> bool {
        self.dispatching() || !self.sent.is_empty()
    }

    /// Whether a run is recorded or sent and not yet retired.
    pub fn in_flight(&self) -> bool {
        !self.sent.is_empty() || self.open.as_ref().is_some_and(|(_, begun)| *begun)
    }

    /// Whether the open run holds dispatches: only then does a write recorded after them come
    /// after nothing but dispatches, as the queue must make it (`wave_queued.rs`).
    pub fn dispatching(&self) -> bool {
        self.queued > 0
    }

    pub fn full(&self) -> bool {
        self.queued >= SLOTS
    }

    /// The open run's command buffer, recording: a new run begins with a barrier from every
    /// submission before it in the queue, so it sees what they wrote.
    pub fn command(&mut self) -> Result<vk::CommandBuffer, Error> {
        if self.open.is_none() {
            let run = match self.spare.pop() {
                Some(run) => run,
                None if self.made < RUNS => {
                    let window = self.made * SLOTS * self.stride;
                    self.made += 1;
                    let commands = Commands::create(&self.context)?;
                    Run { commands, window }
                }
                None => {
                    super::because("runs all in flight");
                    self.oldest()?
                }
            };
            self.open = Some((run, false));
        }
        let Some((run, begun)) = self.open.as_mut() else {
            return Err(Error::Driver("no open wave run".into()));
        };
        if !*begun {
            let command = run.commands.begin()?;
            *begun = true;
            super::wave_run::stream_barrier(&self.context.device, command);
        }
        Ok(run.commands.buffer)
    }

    /// Writes a dispatch's params into the open run's next slot: its dynamic offset.
    pub fn place(&mut self, params: &[u32]) -> Result<u32, Error> {
        let Some((run, _)) = self.open.as_ref() else {
            return Err(Error::Driver("no open wave run".into()));
        };
        let at = run.window + self.queued * self.stride;
        let offset = u32::try_from(at).map_err(|_| Error::Driver("a params slot".into()))?;
        let range = at as usize..(at + self.stride) as usize;
        let slot = self.ring.bytes_mut().get_mut(range);
        let slot = slot.ok_or_else(|| Error::Driver("the params ring is full".into()))?;
        slot.fill(0);
        for (at, word) in params.iter().take(PARAM_WORDS as usize).enumerate() {
            slot[at * 4..at * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.queued += 1;
        self.runs += 1;
        Ok(offset)
    }

    /// Counts a dispatch recorded with no params (a lane dispatch, `wave_lane.rs`).
    pub fn count(&mut self) {
        self.queued += 1;
        self.runs += 1;
    }

    /// Submits the open run, if it recorded anything, and waits for nothing.
    pub fn send(&mut self) -> Result<(), Error> {
        super::wave_flight::follow(&mut self.after, self.open.as_ref().is_some_and(|it| it.1))?;
        let Some((mut run, begun)) = self.open.take() else {
            return Ok(());
        };
        if !begun {
            self.open = Some((run, false));
            return Ok(());
        }
        // Every submission after it in the queue, a draw batch's too, sees what it wrote.
        super::wave_run::stream_barrier(&self.context.device, run.commands.buffer);
        super::wave_run::to_host(&self.context.device, run.commands.buffer);
        self.queued = 0;
        let sent = run.commands.send(None, None);
        self.sent.push(run);
        self.last = Some(sent?);
        Ok(())
    }
}
