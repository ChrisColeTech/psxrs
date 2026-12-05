//! Codec 24, the Opus decoder: the job's input is a run of packets, each after its 16-bit
//! little-endian size; the packet's TOC byte gives its samples. The initialization
//! parameters are the channels, the rate and the channel mapping family (12 bytes, the
//! family may be left out). One or two channels at 48 kHz (family 0) decode through the host;
//! a multistream layout (family 1 or 255) or another output rate stops the run by name.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/opus.rs` (the size prefix, the parameter
//! layout and its checks and result flags, TOC layouts, at most 6 frames and 960 samples a
//! frame, the internal codes `0x1043` and `0xffff8800`).

use std::sync::Arc;

use super::host::{CodecHost, CodecKind, PacketDecoder};
use super::stream::{
    CODEC_ERROR, Encoding, FATAL, INVALID_DATA, INVALID_PARAMETER, NOT_ENOUGH_ROOM,
    NOT_INITIALIZED, Outcome, PARTIAL_INPUT, StreamDecoder, TOO_MANY_CHANNELS,
};
use crate::RegistryError;

const INVALID_PACKET: u32 = 0x1043;
const BAD_FRAME_LAYOUT: u32 = 0xffff_8800;
const RATE: u32 = 48_000;

pub(super) struct Opus {
    host: Arc<dyn CodecHost>,
    decoder: Option<Box<dyn PacketDecoder>>,
    /// The instance's channel limit (flags bits 0-6).
    limit: u32,
    channels: u32,
    encoding: Encoding,
    total: u64,
    samples: Vec<f32>,
}

/// (frames, samples a frame) of a packet, from its TOC byte (RFC 6716 3.1).
pub(super) fn layout(packet: &[u8]) -> (u32, u32) {
    let toc = packet.first().copied().unwrap_or(0);
    let config = u32::from(toc >> 3);
    let frames = match toc & 3 {
        0 => 1,
        3 => u32::from(packet.get(1).copied().unwrap_or(0) & 0x3f),
        _ => 2,
    };
    let samples = match config {
        16.. => 120 << (config & 3),
        12..=15 => 480 << (config & 1),
        _ if config & 3 == 3 => 2880,
        _ => 480 << (config & 3),
    };
    (frames, samples)
}

impl Opus {
    pub fn new(host: Arc<dyn CodecHost>, limit: u32, encoding: Encoding) -> Self {
        Self {
            host,
            decoder: None,
            limit,
            channels: 0,
            encoding,
            total: 0,
            samples: Vec::new(),
        }
    }
}

impl StreamDecoder for Opus {
    fn initialize(&mut self, params: &[u8]) -> Result<Outcome, RegistryError> {
        self.decoder = None;
        self.reset();
        let word = |index: usize| {
            params
                .get(index * 4..index * 4 + 4)
                .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        };
        let (Some(channels), Some(rate)) = (word(0), word(1)) else {
            return Ok(Outcome::failed(INVALID_PARAMETER | FATAL));
        };
        let family = word(2).unwrap_or(0);
        let known_family = matches!(family, 0 | 1 | 255);
        if channels == 0 || channels > 8 || rate == 0 || !known_family {
            return Ok(Outcome::failed(INVALID_PARAMETER | FATAL));
        }
        if family == 0 && channels > 2 {
            return Ok(Outcome::failed(INVALID_PARAMETER | FATAL));
        }
        if channels > self.limit {
            return Ok(Outcome::failed(TOO_MANY_CHANNELS | FATAL));
        }
        if rate != RATE || family != 0 {
            let detail = format!(
                "Opus at {rate} Hz, {channels} channels, mapping family {family}: psxrs decodes \
                 one or two channels at 48 kHz"
            );
            return Err(RegistryError::new("Unimplemented", "libSceAjm", detail));
        }
        self.decoder = Some(self.host.open(CodecKind::Opus, channels, RATE)?);
        self.channels = channels;
        Ok(Outcome::default())
    }

    fn reset(&mut self) {
        self.total = 0;
    }

    fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple: bool,
    ) -> Result<Outcome, RegistryError> {
        let mut outcome = Outcome::default();
        let Some(decoder) = self.decoder.as_mut() else {
            return Ok(Outcome::failed(NOT_INITIALIZED));
        };
        loop {
            let rest = &input[outcome.consumed..];
            let size = match rest {
                [low, high, ..] => usize::from(u16::from_le_bytes([*low, *high])),
                _ => usize::MAX,
            };
            if size > rest.len().saturating_sub(2) {
                if outcome.frames == 0 {
                    outcome.result = PARTIAL_INPUT;
                }
                break;
            }
            let packet = &rest[2..2 + size];
            let (frames, frame_samples) = layout(packet);
            if size == 0 || (packet[0] & 3 == 3 && size < 2) {
                (outcome.result, outcome.internal) = (CODEC_ERROR | INVALID_DATA, INVALID_PACKET);
                break;
            }
            if frames == 0 || frames > 6 || frame_samples > 960 {
                outcome.result = CODEC_ERROR | INVALID_DATA;
                outcome.internal = BAD_FRAME_LAYOUT;
                break;
            }
            let samples = (frames * frame_samples) as usize;
            let bytes = samples * self.channels as usize * self.encoding.bytes();
            if outcome.written + bytes > output.len() {
                if outcome.frames == 0 {
                    outcome.result = NOT_ENOUGH_ROOM;
                }
                break;
            }
            self.samples.clear();
            if let Err(words) = decoder.decode(packet, samples, &mut self.samples) {
                eprintln!("ajm: an Opus packet the host refused ({words}); the job says so");
                (outcome.result, outcome.internal) = (CODEC_ERROR | INVALID_DATA, INVALID_PACKET);
                break;
            }
            let end = outcome.written + bytes;
            self.encoding
                .write(&self.samples, &mut output[outcome.written..end]);
            outcome.written = end;
            outcome.consumed += 2 + size;
            outcome.frames += frames;
            self.total += samples as u64;
            if !multiple {
                break;
            }
        }
        outcome.total = self.total;
        Ok(outcome)
    }
}
