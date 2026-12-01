//! `SceAvPlayerInitData` and `SceAvPlayerPostInitData`: what a title creates a player with.
//! reference-matched: shadPS4Plus `avplayer/avplayer.h:150-250`.

use super::layout::{u32_at, u64_at};

/// `SceAvPlayerInitData`: five allocator words, five file words, two event words, then the
/// settings.
pub(crate) const INIT_BYTES: usize = 120;
const INIT_FRAME_BUFFERS: usize = 104;
const INIT_AUTO_START: usize = 108;
/// `SceAvPlayerPostInitData`: the video decoder type follows the demuxer buffer size.
pub(crate) const POST_INIT_BYTES: usize = 132;
const POST_INIT_VIDEO_DECODER: usize = 4;
/// The second software decoder: pictures are not padded to whole macroblocks.
const VIDEO_DECODER_SOFTWARE2: u32 = 3;

/// The title's allocator: its object and the four functions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Allocator {
    pub object: u64,
    pub allocate: u64,
    pub deallocate: u64,
    pub allocate_texture: u64,
    pub deallocate_texture: u64,
}

/// The title's file reader: its object, open, close, read at an offset, size.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FileCalls {
    pub object: u64,
    pub open: u64,
    pub close: u64,
    pub read_offset: u64,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct InitData {
    pub allocator: Allocator,
    /// None unless the title supplies all four functions.
    pub files: Option<FileCalls>,
    pub event_object: u64,
    pub event_callback: u64,
    pub frame_buffers: i32,
    pub auto_start: bool,
}

pub(crate) fn init_data(bytes: &[u8; INIT_BYTES]) -> InitData {
    let word = |index: usize| u64_at(bytes, index * 8);
    let files = FileCalls {
        object: word(5),
        open: word(6),
        close: word(7),
        read_offset: word(8),
        size: word(9),
    };
    let supplied = [files.open, files.close, files.read_offset, files.size];
    InitData {
        allocator: Allocator {
            object: word(0),
            allocate: word(1),
            deallocate: word(2),
            allocate_texture: word(3),
            deallocate_texture: word(4),
        },
        files: supplied.iter().all(|entry| *entry != 0).then_some(files),
        event_object: word(10),
        event_callback: word(11),
        frame_buffers: u32_at(bytes, INIT_FRAME_BUFFERS).cast_signed(),
        auto_start: bytes[INIT_AUTO_START] != 0,
    }
}

/// Whether the post-init data asks for the decoder that leaves pictures unpadded.
pub(crate) fn unpadded_pictures(post_init: &[u8; POST_INIT_BYTES]) -> bool {
    u32_at(post_init, POST_INIT_VIDEO_DECODER) == VIDEO_DECODER_SOFTWARE2
}
