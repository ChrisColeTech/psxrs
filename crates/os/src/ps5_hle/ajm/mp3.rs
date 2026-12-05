//! Codec 0, the MPEG audio decoder: whole frames from the job's input, each found by its
//! header, decoded by the host one frame at a time. A frame cut by the input's end is not
//! consumed (partial input: the title sends it again with the rest); bytes before a header
//! are skipped as consumed. The frame decides channels and rate; a change opens a new host
//! decoder. A frame the host refuses ends the job with a codec error, consumed.
//!
//! reference-matched: rps5e `ps5hle/audio/ajm/mp3.rs` (whole frames, room checked before each
//! frame, the output in the instance's encoding).

use std::sync::Arc;

use super::host::{CodecHost, CodecKind, PacketDecoder};
use super::mpeg_header::{Header, header};
use super::stream::{
    CODEC_ERROR, Encoding, INVALID_DATA, NOT_ENOUGH_ROOM, Outcome, PARTIAL_INPUT, StreamDecoder,
};
use crate::RegistryError;

/// (layer, rate, channels) of the open host decoder.
type Shape = (u8, u32, u32);

pub(super) struct Mp3 {
    host: Arc<dyn CodecHost>,
    decoder: Option<(Shape, Box<dyn PacketDecoder>)>,
    encoding: Encoding,
    total: u64,
    samples: Vec<f32>,
}

impl Mp3 {
    pub fn new(host: Arc<dyn CodecHost>, encoding: Encoding) -> Self {
        Self {
            host,
            decoder: None,
            encoding,
            total: 0,
            samples: Vec::new(),
        }
    }

    fn decoder(&mut self, frame: &Header) -> Result<&mut Box<dyn PacketDecoder>, RegistryError> {
        let shape = (frame.layer, frame.rate, frame.channels);
        if self.decoder.as_ref().map(|(open, _)| *open) != Some(shape) {
            let opened = self
                .host
                .open(CodecKind::Mpeg, frame.channels, frame.rate)?;
            self.decoder = Some((shape, opened));
        }
        match self.decoder.as_mut() {
            Some((_, decoder)) => Ok(decoder),
            None => Err(RegistryError::new("libSceAjm", "MP3", "no host decoder")),
        }
    }
}

/// The first header at or after `from` (a header may still be cut: the caller checks).
fn next_header(input: &[u8], from: usize) -> Option<(usize, Header)> {
    (from..input.len()).find_map(|at| header(&input[at..]).map(|frame| (at, frame)))
}

impl StreamDecoder for Mp3 {
    fn initialize(&mut self, _params: &[u8]) -> Result<Outcome, RegistryError> {
        self.reset();
        Ok(Outcome::default())
    }

    fn reset(&mut self) {
        self.decoder = None;
        self.total = 0;
    }

    fn decode(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        multiple: bool,
    ) -> Result<Outcome, RegistryError> {
        let mut outcome = Outcome::default();
        let mut at = 0;
        loop {
            let Some((start, frame)) = next_header(input, at) else {
                // Three bytes or fewer at the end may still begin a header.
                at = at.max(input.len().saturating_sub(3));
                break;
            };
            at = start;
            if start + frame.length > input.len() {
                break;
            }
            let bytes = frame.samples * frame.channels as usize * self.encoding.bytes();
            if outcome.written + bytes > output.len() {
                if outcome.frames == 0 {
                    outcome.result = NOT_ENOUGH_ROOM;
                }
                break;
            }
            let packet = &input[start..start + frame.length];
            let mut samples = std::mem::take(&mut self.samples);
            samples.clear();
            let decoded = self
                .decoder(&frame)?
                .decode(packet, frame.samples, &mut samples);
            at = start + frame.length;
            if let Err(words) = decoded {
                eprintln!("ajm: an MP3 frame the host refused ({words}); the job says so");
                self.samples = samples;
                self.decoder = None;
                outcome.result = CODEC_ERROR | INVALID_DATA;
                break;
            }
            let end = outcome.written + bytes;
            self.encoding
                .write(&samples, &mut output[outcome.written..end]);
            self.samples = samples;
            outcome.written = end;
            outcome.frames += 1;
            self.total += frame.samples as u64;
            if !multiple {
                break;
            }
        }
        if outcome.frames == 0 && outcome.result == 0 {
            outcome.result = PARTIAL_INPUT;
        }
        outcome.consumed = at;
        outcome.total = self.total;
        Ok(outcome)
    }
}
