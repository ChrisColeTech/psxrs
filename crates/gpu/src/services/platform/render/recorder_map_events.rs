//! Scalar rows in recorder order. Batch and pass zero mean the window
//! started in the middle. A command buffer handle alone is not a lifetime.
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufWriter, Write};
use std::num::NonZeroU64;

use ash::vk::{self, Handle};

use super::super::Target;
use super::{Map, Row, Window, window};
use crate::services::renderer::request::{DrawRequest, StageRequest, TargetSpec};

/// The next ready stamp on this producer bounds the preceding push's return.
/// A job taken before that stamp may already have waited in the queue.
pub(crate) struct Ready(NonZeroU64, u64);

impl Ready {
    pub(super) fn new(at: u64) -> Option<Self> {
        let at = NonZeroU64::new(at)?;
        let mut hash = DefaultHasher::new();
        std::thread::current().id().hash(&mut hash);
        Some(Self(at, hash.finish()))
    }

    pub(crate) fn taken(self) -> [u64; 3] {
        [self.0.get(), window().map_or(0, Window::now), self.1]
    }
}

impl Map {
    pub(in crate::services::platform::render) fn batch(&mut self, buffer: vk::CommandBuffer) {
        if let Some(counts) = &mut self.counts {
            counts.finish(false);
        }
        self.batch += 1;
        self.pass = 0;
        self.sync();
        self.push('B', [self.now(), buffer.as_raw()]);
    }

    /// Snapshot generations before this draw changes attachment write counts.
    pub(in crate::services::platform::render) fn prepare(
        &mut self,
        request: &DrawRequest,
        targets: &HashMap<u64, Target>,
    ) {
        self.pass += 1;
        let mut note = |slot, spec: &TargetSpec| {
            let target = targets.get(&spec.address);
            let generation = target.map_or(0, |t| t.generation);
            let writes = target.map_or(0, |t| t.writes);
            self.attachment(slot, spec, generation, writes);
        };
        for color in &request.colors {
            note(u64::from(color.index) + 1, &color.target);
        }
        if let Some(depth) = &request.depth {
            note(0, &depth.target);
        }
    }

    pub(super) fn attachment(
        &mut self,
        slot: u64,
        spec: &TargetSpec,
        generation: u64,
        writes: u64,
    ) {
        self.push(
            'A',
            [
                slot,
                spec.address,
                generation,
                writes,
                spec.level.into(),
                spec.layer.into(),
                spec.format.as_raw() as u64,
            ],
        );
    }

    pub(in crate::services::platform::render) fn copy(
        &mut self,
        start: u64,
        source: u64,
        target: &Target,
        region: &vk::ImageCopy,
    ) {
        let end = self.now();
        self.region(
            [start, end],
            source,
            target.generation,
            target.writes,
            region,
        );
    }

    pub(super) fn region(
        &mut self,
        [start, end]: [u64; 2],
        source: u64,
        generation: u64,
        writes: u64,
        region: &vk::ImageCopy,
    ) {
        self.push(
            'C',
            [
                start,
                end,
                source,
                generation,
                writes,
                region.extent.width.into(),
                region.extent.height.into(),
                region.src_subresource.aspect_mask.as_raw().into(),
            ],
        );
    }

    pub(in crate::services::platform::render) fn open(&mut self, start: u64, area: vk::Extent2D) {
        self.push(
            'P',
            [start, self.now(), area.width.into(), area.height.into()],
        );
    }

    pub(in crate::services::platform::render) fn close(&mut self, start: u64) {
        self.push('E', [start, self.now()]);
        if let Some(counts) = &mut self.counts {
            counts.finish(false);
        }
    }

    pub(in crate::services::platform::render) fn draw(
        &mut self,
        start: u64,
        request: &DrawRequest,
    ) {
        let end = self.now();
        let [ready, taken, producer] = self.job;
        let pixel = request.pixel.as_ref();
        let guest = pixel.and_then(|it| it.trace.as_ref()).map(|it| it.hash);
        self.push(
            'D',
            [
                ready,
                taken,
                self.entered,
                start,
                end,
                pixel.map_or(0, linked),
                pixel.map_or(0, |it| it.spirv.len() as u64),
                guest.unwrap_or_default(),
                u64::from(guest.is_some()),
                producer,
            ],
        );
    }

    pub(super) fn write(&self, mut out: impl Write) -> io::Result<()> {
        let version = if self.counts.is_some() {
            "v2-counts"
        } else {
            "v1"
        };
        writeln!(out, "recorder-map-{version} ns")?;
        for Row(kind, batch, pass, data) in &self.rows {
            writeln!(out, "{kind} {batch} {pass} {data:?}")?;
        }
        writeln!(out, "end {} lost {}", self.rows.len(), self.lost)?;
        out.flush()
    }

    pub(super) fn publish(self, path: &std::path::Path) {
        let save = move || {
            let file = std::fs::File::create_new(path)?;
            self.write(BufWriter::new(file))
        };
        if let Err(error) = save() {
            eprintln!("recorder map {}: {error}", path.display());
        }
    }
}

/// Shared's Hash writes its precomputed hash, not the module's thousands of words.
fn linked(stage: &StageRequest) -> u64 {
    let mut hash = DefaultHasher::new();
    stage.spirv.hash(&mut hash);
    hash.finish()
}
