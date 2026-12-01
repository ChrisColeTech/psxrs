//! A player's opened movie: its streams in the file's track order, the enabled ones, each
//! stream's shown part (its edit), the buffers the title's allocator gave, the data decoded
//! ahead, and the playback clock.

use std::collections::VecDeque;

use super::edit_list::{Edit, Track};
use super::media::{MediaDecoder, MediaStream, StreamKind, VideoFrame};
use super::player::Ring;
use crate::RegistryError;

const MICROSECONDS: u64 = 1_000_000;

pub(crate) struct Movie {
    pub decoder: Box<dyn MediaDecoder>,
    /// The decoder's stream behind each stream the title sees: the file's tracks in order,
    /// then whatever else the decoder found.
    order: Vec<usize>,
    /// Each decoder stream's shown part, when the file names one.
    edits: Vec<Option<Edit>>,
    /// The enabled streams, as the decoder numbers them.
    pub video: Option<usize>,
    pub audio: Option<usize>,
    pub textures: Ring,
    pub sounds: Ring,
    /// The next picture, decoded and waiting for its time.
    pub picture: Option<VideoFrame>,
    pub video_ended: bool,
    pub audio_ended: bool,
    /// Decoded PCM not handed out yet, and the time of its first sample.
    pub pcm: VecDeque<i16>,
    pub pcm_time_us: u64,
    /// The time of the audio handed out last: what pictures are held against.
    pub heard_us: Option<u64>,
    /// The host clock at the start, less the time spent paused.
    pub started_ms: u64,
    pub paused_ms: Option<u64>,
}

impl Movie {
    /// A track is the decoder's next unclaimed stream of its kind.
    pub(crate) fn new(decoder: Box<dyn MediaDecoder>, tracks: &[Track]) -> Self {
        let streams = decoder.streams();
        let mut edits = vec![None; streams.len()];
        let mut order = Vec::new();
        for track in tracks {
            let free = |(index, stream): (usize, &MediaStream)| {
                (stream.kind == track.kind && !order.contains(&index)).then_some(index)
            };
            if let Some(index) = streams.iter().enumerate().find_map(free) {
                edits[index] = track.edit;
                order.push(index);
            }
        }
        let rest: Vec<usize> = (0..streams.len()).filter(|i| !order.contains(i)).collect();
        order.extend(rest);
        Self {
            decoder,
            order,
            edits,
            video: None,
            audio: None,
            textures: Ring::default(),
            sounds: Ring::default(),
            picture: None,
            video_ended: false,
            audio_ended: false,
            pcm: VecDeque::new(),
            pcm_time_us: 0,
            heard_us: None,
            started_ms: 0,
            paused_ms: None,
        }
    }

    pub(crate) fn stream_count(&self) -> usize {
        self.order.len()
    }

    /// The stream the title numbers `index`.
    pub(crate) fn stream(&self, index: usize) -> Option<&MediaStream> {
        self.decoder.streams().get(*self.order.get(index)?)
    }

    /// Enables the stream the title numbers `index`: the last enabled video and audio
    /// streams are the ones played. False: no such stream.
    pub(crate) fn enable(&mut self, index: usize) -> Result<bool, RegistryError> {
        let Some((stream, kind)) = self.order.get(index).copied().and_then(|stream| {
            let kind = self.decoder.streams().get(stream)?.kind;
            Some((stream, kind))
        }) else {
            return Ok(false);
        };
        match kind {
            StreamKind::Video => self.video = Some(stream),
            StreamKind::Audio => self.audio = Some(stream),
            StreamKind::Other => return Ok(true),
        }
        self.decoder.select(stream)?;
        Ok(true)
    }

    /// Enables the first video and the first audio stream (a player that starts itself).
    pub(crate) fn enable_first(&mut self) -> Result<(), RegistryError> {
        for kind in [StreamKind::Video, StreamKind::Audio] {
            let first = (0..self.order.len()).find(|index| {
                self.stream(*index)
                    .is_some_and(|stream| stream.kind == kind)
            });
            if let Some(index) = first {
                self.enable(index)?;
            }
        }
        Ok(())
    }

    /// The next picture the movie shows, at its movie time; None at the stream's end.
    pub(crate) fn next_picture(
        &mut self,
        stream: usize,
    ) -> Result<Option<VideoFrame>, RegistryError> {
        let edit = self.edits.get(stream).copied().flatten();
        while let Some(mut frame) = self.decoder.video(stream)? {
            match edit.map(|edit| edit.movie_us(frame.timestamp_us)) {
                None => return Ok(Some(frame)),
                Some(Some(time)) => {
                    frame.timestamp_us = time;
                    return Ok(Some(frame));
                }
                Some(None) => {}
            }
        }
        Ok(None)
    }

    /// The next PCM the movie plays, with the movie time of its first sample: a decoded
    /// block without the frames outside the stream's edit (an encoder's priming samples).
    /// None at the stream's end.
    pub(crate) fn next_pcm(
        &mut self,
        stream: usize,
    ) -> Result<Option<(u64, Vec<i16>)>, RegistryError> {
        let (channels, rate) = match self.decoder.streams().get(stream) {
            Some(stream) => (
                usize::from(stream.channels).max(1),
                u64::from(stream.sample_rate).max(1),
            ),
            None => return Ok(None),
        };
        let edit = self.edits.get(stream).copied().flatten();
        let frames_at = |us: u64| (us.saturating_mul(rate) + MICROSECONDS / 2) / MICROSECONDS;
        while let Some(mut block) = self.decoder.audio(stream)? {
            let Some(edit) = edit else {
                return Ok(Some((block.timestamp_us, block.samples)));
            };
            let first = frames_at(block.timestamp_us);
            let last = first + (block.samples.len() / channels) as u64;
            let (from, to) = (frames_at(edit.start_us), frames_at(edit.end_us));
            let (keep_from, keep_to) = (first.max(from), last.min(to));
            if keep_from < keep_to {
                let skipped = (keep_from - first) as usize * channels;
                block
                    .samples
                    .truncate((keep_to - first) as usize * channels);
                block.samples.drain(..skipped);
                let time = (keep_from - from) * MICROSECONDS / rate;
                return Ok(Some((time, block.samples)));
            }
        }
        Ok(None)
    }

    /// Playback from the first picture and sample, with the clock at `now_ms`.
    pub(crate) fn restart(&mut self, now_ms: u64, rewind: bool) -> Result<(), RegistryError> {
        if rewind {
            self.decoder.rewind()?;
        }
        self.picture = None;
        self.pcm.clear();
        self.pcm_time_us = 0;
        self.heard_us = None;
        self.video_ended = self.video.is_none();
        self.audio_ended = self.audio.is_none();
        self.started_ms = now_ms;
        self.paused_ms = None;
        Ok(())
    }

    /// Milliseconds played, not counting pauses.
    pub(crate) fn played_ms(&self, now_ms: u64) -> u64 {
        self.paused_ms
            .unwrap_or(now_ms)
            .saturating_sub(self.started_ms)
    }

    /// Whether every enabled stream has been decoded and handed out to its end.
    pub(crate) fn finished(&self) -> bool {
        self.video_ended && self.audio_ended && self.picture.is_none() && self.pcm.is_empty()
    }
}
