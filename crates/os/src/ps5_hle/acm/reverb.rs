//! `sceAcm_ConvReverb_SharedInput(batch, mode, input, count, filters[], gains[], outputs[])`:
//! a uniformly partitioned convolution of one input ring against `count` filters. The call
//! advances the ring (the newest block one slot back), adds a transform of each input
//! channel's new block into its slot (an `fft` job), then the convolution job.
//!
//! What GTA VI shows (its one call, `0x14078a3a1`, the reverb at `0x140789da0`, set up by
//! `0x14838ee70` and `0x14838f370`): one filter, gain 1.0, an error-less start, then a wait
//! with timeout 0 on the next block and a copy of each output channel's **second** buffer
//! (the output's field `+0x10`) into the mix, never cleared between blocks; so a block is
//! written there whole, and the first buffer (`+0x08`, also `block` floats, zeroed once) is
//! the overlap kept for the next block. The input structure is 40 bytes (GTA VI's output
//! structure follows it). A filter block is the `2 * block` transform of `block` response
//! samples and the input block is zero-padded the same way, so overlap-add: output = gain *
//! (first half of the inverse of the sum over k of ring block k times filter block k, plus the
//! kept overlap); the second half is kept.
//!
//! reference-matched: AnyPS5 `Export.cpp` (the input structure, the checks, their order and
//! codes, the ring's advance, the channel routes; an 8-byte header, a 40-byte record per 8
//! routes of a channel and a 0x280-byte descriptor taken from the buffer's end for each).

use super::fft::{commit, records};
use super::guest::{self, pointer, u32_at, u64_at};
use super::run::{Job, Reverb, routes};
use super::{Acm, BAD_POINTER, BATCH_FULL, arg, dsp, filters};
use crate::{Args, RegistryError};

const BLOCKS: [u32; 4] = [128, 256, 512, 1024];
const HEADER: u64 = 8;
const DESCRIPTOR: u64 = 0x280;
const RECORD: u64 = 40;
const ROUTES_A_RECORD: usize = 8;

/// `{block, ring blocks, channels, format, newest, available}`, the ring buffers, the inputs.
fn input(args: &dyn Args, at: u64) -> Option<([u32; 6], u64, u64)> {
    let mut words = [0; 6];
    for (index, word) in words.iter_mut().enumerate() {
        *word = u32_at(args, at + 4 * index as u64)?;
    }
    Some((words, u64_at(args, at + 0x18)?, u64_at(args, at + 0x20)?))
}

impl Acm {
    pub(super) fn conv_reverb_shared_input(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (batch, mode, at, count) = (arg(args, 0), arg(args, 1), arg(args, 2), arg(args, 3));
        let (filter_list, gains) = (arg(args, 4), arg(args, 5));
        let outputs = args.stack(0).unwrap_or(0);
        if batch == 0 || mode != 1 || at == 0 || filter_list == 0 {
            return Ok(BAD_POINTER);
        }
        let Some((words, history, sources)) = input(args, at) else {
            return Ok(BAD_POINTER);
        };
        let [block, ring, channels, format, current, available] = words;
        if !BLOCKS.contains(&block) {
            return Ok(BAD_POINTER);
        }
        for index in 0..count {
            let blocks = pointer(args, filter_list, index).and_then(|at| u32_at(args, at + 4));
            if blocks.unwrap_or(0) == 0 {
                return Ok(BAD_POINTER);
            }
        }
        let slot = u64::from(block) * dsp::bin_bytes(format) as u64;
        if history == 0 || ring == 0 || (available != 0 && current != 0 && current > ring) {
            return Ok(BAD_POINTER);
        }
        if u64::from(ring) * slot > u64::from(u32::MAX) {
            return Ok(BAD_POINTER);
        }
        let newest = if available == 0 || current == 0 {
            ring
        } else {
            current
        } - 1;
        let available = (available + 1).min(ring);
        let advanced = [newest.to_le_bytes(), available.to_le_bytes()].concat();
        if args.write_memory(at + 0x10, &advanced).is_err() {
            return Ok(BAD_POINTER);
        }
        if channels == 0 || channels > 256 || sources == 0 || format > 1 {
            return Ok(BAD_POINTER);
        }
        let (mut rings, mut pairs) = (Vec::new(), Vec::new());
        for index in 0..u64::from(channels) {
            let ring_buffer = filters::buffer(args, history, index);
            let (Some((samples, metadata)), Some(source)) =
                (ring_buffer, pointer(args, sources, index))
            else {
                return Ok(BAD_POINTER);
            };
            if metadata != 0 || samples == 0 || source == 0 {
                return Ok(BAD_POINTER);
            }
            rings.push(samples);
            pairs.push((source, samples + u64::from(newest) * slot));
        }
        let Some(mut info) = guest::info(args, batch) else {
            return Ok(BAD_POINTER);
        };
        let (size, n) = (info.size, 2 * block as usize);
        let (start, transform) = match records(&mut info, n, format, pairs) {
            Ok(kept) => kept,
            Err(code) => return Ok(code),
        };
        if count == 0 || outputs == 0 {
            return Ok(BAD_POINTER);
        }
        let header = info.offset;
        if info.size.saturating_sub(header) < HEADER {
            return Ok(BATCH_FULL);
        }
        info.offset += HEADER;
        let mut kept = Vec::new();
        for index in 0..count {
            let gain = match gains {
                0 => Some(1.0),
                _ => u32_at(args, gains + 4 * index).map(f32::from_bits),
            };
            let place = (
                pointer(args, filter_list, index),
                pointer(args, outputs, index),
                gain,
            );
            let (Some(filter_at), Some(output_at), Some(gain)) = place else {
                return Ok(BAD_POINTER);
            };
            match filters::read(args, (filter_at, output_at, gain), block, channels as usize)? {
                Ok(filter) => kept.push(filter),
                Err(code) => return Ok(code),
            }
        }
        let inputs = channels as usize;
        let per_channel: usize = kept
            .iter()
            .map(|filter| routes(0, inputs, filter.channels.len()).len())
            .sum();
        for _ in 0..inputs * per_channel.div_ceil(ROUTES_A_RECORD) {
            let room = info.size.checked_sub(DESCRIPTOR + info.offset);
            if room.is_none_or(|room| room < RECORD) {
                return Ok(BATCH_FULL);
            }
            info.offset += RECORD;
            info.size -= DESCRIPTOR;
        }
        let descriptors = vec![0; (size - info.size) as usize];
        if args
            .write_memory(info.buffer + info.size, &descriptors)
            .is_err()
        {
            return Ok(BAD_POINTER);
        }
        if !commit(args, batch, start, info) {
            return Ok(BAD_POINTER);
        }
        let reverb = Reverb {
            n,
            format,
            ring_blocks: ring,
            current: newest,
            available,
            history: rings,
            filters: kept,
        };
        self.keep(info.buffer, start, transform)?;
        self.keep(info.buffer, header, Job::Reverb(reverb))?;
        Ok(0)
    }
}
