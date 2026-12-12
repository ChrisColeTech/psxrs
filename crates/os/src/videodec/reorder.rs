//! The console's decoder hands pictures back in display order: a stream with B-frames gives
//! no picture for its first few access units, then one a unit, each the lowest order count
//! waiting, and the rest at the flush. A host decoder emits them in decode order (VideoToolbox
//! calls back as each one is decoded), so this wrapper holds them: a picture is let out once
//! more than the SPS's `max_num_reorder_frames` wait (H.264 §C.4.5.3's "bumping"), and the
//! host's picture keeps the title's own pts and attached value.

use std::collections::{HashMap, VecDeque};

use super::stream::{Place, Stream};
use super::{Picture, VideoDecoder};
use crate::RegistryError;

/// Access units whose picture may still be on its way out of the host decoder.
const IN_FLIGHT: u64 = 64;
/// How many emptied picture buffers are kept for reuse.
const SPARE_BUFFERS: usize = 4;
/// A flush asks the host for what it still holds at most this many times.
const DRAIN_LIMIT: usize = 32;

struct Held {
    order: (u64, i64),
    picture: Picture,
    bytes: Vec<u8>,
}

/// The title's own values for an access unit, and its place when the stream gives one.
struct Tag {
    pts: u64,
    attached: u64,
    place: Option<Place>,
}

pub(crate) struct DisplayOrder {
    host: Box<dyn VideoDecoder>,
    stream: Stream,
    next: u64,
    tags: HashMap<u64, Tag>,
    held: Vec<Held>,
    ready: VecDeque<Held>,
    spare: Vec<Vec<u8>>,
}

impl DisplayOrder {
    pub(crate) fn new(host: Box<dyn VideoDecoder>) -> Self {
        Self {
            host,
            stream: Stream::default(),
            next: 0,
            tags: HashMap::new(),
            held: Vec::new(),
            ready: VecDeque::new(),
            spare: Vec::new(),
        }
    }

    fn buffer(&mut self, size: usize) -> Vec<u8> {
        let mut bytes = self.spare.pop().unwrap_or_default();
        bytes.resize(size, 0);
        bytes
    }

    /// A host picture joins the waiting ones under its access unit's key; one with no
    /// place (its headers unread) is shown after every waiting picture, in decode order.
    fn take(&mut self, picture: Picture, bytes: Vec<u8>) {
        let Some(tag) = self.tags.remove(&picture.attached) else {
            return self.recycle(bytes);
        };
        let picture = Picture {
            pts: tag.pts,
            attached: tag.attached,
            ..picture
        };
        let Some(place) = tag.place else {
            self.release_all();
            return self.ready.push_back(Held {
                order: (0, 0),
                picture,
                bytes,
            });
        };
        self.held.push(Held {
            order: place.order,
            picture,
            bytes,
        });
        while self.held.len() > place.reorder as usize {
            self.release_first();
        }
    }

    /// The waiting picture with the lowest order count goes to the ready queue.
    fn release_first(&mut self) {
        let first = self
            .held
            .iter()
            .enumerate()
            .min_by_key(|(_, held)| held.order);
        if let Some((index, _)) = first {
            let held = self.held.remove(index);
            self.ready.push_back(held);
        }
    }

    fn release_all(&mut self) {
        while !self.held.is_empty() {
            self.release_first();
        }
    }

    /// The next ready picture, copied into the title's frame.
    fn hand_out(&mut self, frame: &mut [u8]) -> Option<Picture> {
        let held = self.ready.pop_front()?;
        let size = held.bytes.len().min(frame.len());
        frame[..size].copy_from_slice(&held.bytes[..size]);
        self.recycle(held.bytes);
        Some(held.picture)
    }

    fn recycle(&mut self, bytes: Vec<u8>) {
        if self.spare.len() < SPARE_BUFFERS {
            self.spare.push(bytes);
        }
    }
}

impl VideoDecoder for DisplayOrder {
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError> {
        let key = self.next;
        self.next += 1;
        let place = self.stream.place(au);
        self.tags.insert(
            key,
            Tag {
                pts,
                attached,
                place,
            },
        );
        self.tags.retain(|&tagged, _| tagged + IN_FLIGHT > key);
        let mut bytes = self.buffer(frame.len());
        match self.host.decode(au, pts, key, &mut bytes)? {
            Some(picture) => self.take(picture, bytes),
            None => self.recycle(bytes),
        }
        Ok(self.hand_out(frame))
    }

    fn flush(&mut self, frame: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        for _ in 0..DRAIN_LIMIT {
            let mut bytes = self.buffer(frame.len());
            let Some(picture) = self.host.flush(&mut bytes)? else {
                self.recycle(bytes);
                break;
            };
            self.take(picture, bytes);
        }
        if self.ready.is_empty() {
            self.release_first();
        }
        Ok(self.hand_out(frame))
    }

    fn reset(&mut self) {
        self.host.reset();
        self.stream.reset();
        self.tags.clear();
        self.held.clear();
        self.ready.clear();
    }

    fn display_order(&self) -> bool {
        true
    }
}
