//! A scripted movie decoder: 6 x 4 pictures 33 ms apart, stereo 48 kHz blocks of chosen
//! lengths, and a record of what it was asked.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use os::{
    AudioBlock, MediaDecoder, MediaHost, MediaStream, OpenError, RegistryError, StreamKind,
    VideoFrame,
};

fn stream(kind: StreamKind) -> MediaStream {
    MediaStream {
        kind,
        width: 6,
        height: 4,
        frame_rate: 30,
        pixel_aspect: 1.0,
        channels: 2,
        sample_rate: 48_000,
        duration_ms: 100,
        language: *b"eng\0",
    }
}

/// What the scripted host decodes, and what it was asked.
#[derive(Default)]
pub(crate) struct Script {
    pub kinds: Vec<StreamKind>,
    pub pictures: usize,
    /// Frames per audio block.
    pub blocks: Vec<usize>,
    pub refuse: bool,
    pub opened: Mutex<Vec<Vec<u8>>>,
    pub rewinds: Arc<AtomicUsize>,
}

/// Picture `index`: luma bytes `index * 32 + position`, chroma 0x80 + index.
pub(crate) fn picture(index: usize) -> VideoFrame {
    let mut nv12: Vec<u8> = (0..24).map(|at| (index * 32 + at) as u8).collect();
    nv12.extend([0x80 + index as u8; 12]);
    VideoFrame {
        width: 6,
        height: 4,
        timestamp_us: index as u64 * 33_000,
        full_range: false,
        nv12,
    }
}

struct Decoder {
    streams: Vec<MediaStream>,
    pictures: usize,
    blocks: Vec<usize>,
    rewinds: Arc<AtomicUsize>,
    at: (usize, usize),
}

impl MediaDecoder for Decoder {
    fn streams(&self) -> &[MediaStream] {
        &self.streams
    }

    fn select(&mut self, _stream: usize) -> Result<(), RegistryError> {
        Ok(())
    }

    fn video(&mut self, _stream: usize) -> Result<Option<VideoFrame>, RegistryError> {
        self.at.0 += 1;
        Ok((self.at.0 <= self.pictures).then(|| picture(self.at.0 - 1)))
    }

    fn audio(&mut self, _stream: usize) -> Result<Option<AudioBlock>, RegistryError> {
        let before: usize = self.blocks.iter().take(self.at.1).sum();
        let Some(frames) = self.blocks.get(self.at.1) else {
            return Ok(None);
        };
        self.at.1 += 1;
        Ok(Some(AudioBlock {
            timestamp_us: before as u64 * 1_000_000 / 48_000,
            samples: (0..frames * 2).map(|at| (before * 2 + at) as i16).collect(),
        }))
    }

    fn rewind(&mut self) -> Result<(), RegistryError> {
        self.rewinds.fetch_add(1, Ordering::SeqCst);
        self.at = (0, 0);
        Ok(())
    }
}

impl MediaHost for Script {
    fn open(&self, bytes: Vec<u8>) -> Result<Box<dyn MediaDecoder>, OpenError> {
        if self.refuse {
            return Err(OpenError::Unsupported("scripted refusal".to_owned()));
        }
        self.opened.lock().expect("opened").push(bytes);
        Ok(Box::new(Decoder {
            streams: self.kinds.iter().map(|kind| stream(*kind)).collect(),
            pictures: self.pictures,
            blocks: self.blocks.clone(),
            rewinds: Arc::clone(&self.rewinds),
            at: (0, 0),
        }))
    }
}
