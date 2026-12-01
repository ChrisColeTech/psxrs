//! A sampler voice's source: queued waveform blocks of 16-bit or float PCM in guest memory,
//! read as they play and resampled to the system's rate by linear interpolation.
//! reference-matched: rps5e `crates/ps5hle/src/audio/ngs2/engine.rs:596-616` (the block),
//! `:1838-1920` (queueing: the flags, a block cut to the frames its data holds, a repeating
//! block needing all of them), `:2255-2265` (repeats count down, `0xffffffff` never ends),
//! `:2532-2540` (interpolation between neighbouring frames). A frame past a block's last
//! holds that last frame; the reference reads into the next block there.

use std::collections::VecDeque;

use super::layout::REPEAT_FOREVER;
use crate::{Args, RegistryError};

#[derive(Clone, Debug)]
pub(crate) struct Block {
    /// The guest address of the block's first frame; 0 for a block of silence.
    pub data: u64,
    /// Frames to play, after the skipped ones were cut off.
    pub frames: u32,
    pub repeats: u32,
}

#[derive(Default)]
pub(crate) struct Sampler {
    pub float: bool,
    /// The waveform's own rate, and the pitch ratio a title set (1 when it set none).
    pub rate: u32,
    pub pitch: Option<f32>,
    pub blocks: VecDeque<Block>,
    /// More blocks may follow: an empty queue is a pause in the stream, not its end.
    pub streaming: bool,
    /// Where in the first block playback is, in frames.
    position: f64,
}

impl Sampler {
    pub fn frame_bytes(&self, channels: usize) -> u64 {
        (channels * if self.float { 4 } else { 2 }) as u64
    }

    pub fn clear(&mut self) {
        self.blocks.clear();
        self.position = 0.0;
    }

    /// Whether the stream is over: nothing queued and nothing more announced.
    pub fn finished(&self) -> bool {
        self.blocks.is_empty() && !self.streaming
    }

    /// Fills `out` (`grain` samples per channel, channel after channel) from the queue.
    /// True when anything was written.
    pub fn produce(
        &mut self,
        args: &dyn Args,
        channels: usize,
        system_rate: u32,
        out: &mut [f32],
    ) -> Result<bool, RegistryError> {
        let grain = out.len() / channels.max(1);
        let step = f64::from(self.rate) * f64::from(self.pitch.unwrap_or(1.0))
            / f64::from(system_rate.max(1));
        let mut written = 0;
        while written < grain {
            let Some(block) = self.blocks.front().cloned() else {
                break;
            };
            let frames = f64::from(block.frames);
            if self.position >= frames {
                self.position -= frames;
                self.finish_block();
                continue;
            }
            // the output samples this block still covers at this step
            let left = if step > 0.0 {
                ((frames - self.position) / step).ceil() as usize
            } else {
                grain
            };
            let count = left.clamp(1, grain - written);
            let first = self.position as u64;
            let last = ((self.position + step * (count - 1) as f64) as u64 + 1)
                .min(u64::from(block.frames) - 1);
            let source = self.read(args, &block, channels, first, last)?;
            for index in 0..count {
                let place = self.position + step * index as f64 - first as f64;
                let (frame, blend) = (place as usize, place.fract() as f32);
                for channel in 0..channels {
                    let at = |frame: usize| {
                        let frame = frame.min((last - first) as usize);
                        source[frame * channels + channel]
                    };
                    let value = at(frame) + (at(frame + 1) - at(frame)) * blend;
                    out[channel * grain + written + index] = value;
                }
            }
            self.position += step * count as f64;
            written += count;
            if step == 0.0 {
                break;
            }
        }
        // a block that ended exactly with the grain is finished now, not a grain later
        while let Some(frames) = self.blocks.front().map(|block| f64::from(block.frames)) {
            if self.position < frames {
                break;
            }
            self.position -= frames;
            self.finish_block();
        }
        Ok(written != 0)
    }

    fn finish_block(&mut self) {
        match self.blocks.front_mut() {
            Some(block) if block.repeats == REPEAT_FOREVER => {}
            Some(block) if block.repeats != 0 => block.repeats -= 1,
            _ => {
                self.blocks.pop_front();
            }
        }
    }

    /// Frames `first..=last` of a block as samples in -1..1, frame after frame.
    fn read(
        &self,
        args: &dyn Args,
        block: &Block,
        channels: usize,
        first: u64,
        last: u64,
    ) -> Result<Vec<f32>, RegistryError> {
        let frame_bytes = self.frame_bytes(channels);
        let mut bytes = vec![0u8; ((last - first + 1) * frame_bytes) as usize];
        if block.data != 0 {
            args.read_memory(block.data + first * frame_bytes, &mut bytes)?;
        }
        Ok(if self.float {
            let (samples, _) = bytes.as_chunks::<4>();
            samples.iter().map(|raw| f32::from_le_bytes(*raw)).collect()
        } else {
            let (samples, _) = bytes.as_chunks::<2>();
            let scale = |raw: &[u8; 2]| f32::from(i16::from_le_bytes(*raw)) / 32_768.0;
            samples.iter().map(scale).collect()
        })
    }
}
