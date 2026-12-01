//! `libSceAvPlayer` over a scripted decoder: what the library asks of the title (buffers,
//! file reads, events), and what a title reads back picture by picture (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod av_player_fixture;
#[allow(dead_code)]
mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use av_player_fixture::script::Script;
use av_player_fixture::{Fixture, HEAP, OUT};
use os::StreamKind;

const INVALID: u64 = 0x806a_0001;
const FAILED: u64 = 0x806a_0002;
const COUNT: &str = "hdTyRzCXQeQ";
const INFO: &str = "d8FcbzfAdQw";
const ENABLE: &str = "ODJK2sn9w4A";
const START: &str = "ET4Gr-Uu07s";
const STOP: &str = "ZC17w3vB5Lo";
const PAUSE: &str = "9y5v+fGN4Wk";
const ACTIVE: &str = "UbQoYawOsfY";
const CLOSE: &str = "NkJwDzKmIlw";
const VIDEO: &str = "o3+RWnHViSg";
const VIDEO_EX: &str = "JdksQu8pNdQ";
const AUDIO: &str = "Wnp1OVcrZgk";

fn folder(test: &str, file: &str, bytes: &[u8]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-av-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    std::fs::write(root.join(file), bytes).expect("movie");
    root
}

fn script(kinds: &[StreamKind], pictures: usize, blocks: &[usize]) -> Arc<Script> {
    Arc::new(Script {
        kinds: kinds.to_vec(),
        pictures,
        blocks: blocks.to_vec(),
        ..Script::default()
    })
}

#[test]
fn a_mounted_movie_plays_into_the_titles_buffers_in_time_with_its_audio() {
    let movie = b"\0\0\0\x18ftypmp42 the bytes".to_vec();
    let script = script(&[StreamKind::Video, StreamKind::Audio], 3, &[1500, 600]);
    let title = Fixture::new(script.clone(), folder("play", "movie.mp4", &movie), vec![]);
    assert_eq!(title.call("aS66RI0gGgo", vec![0]), 0, "no init data");
    title.poke(av_player_fixture::INIT, &[0; 120]);
    let early = title.call("aS66RI0gGgo", vec![av_player_fixture::INIT]);
    assert_eq!(early, 0, "no allocators");
    let player = title.init(false, true, 0);
    assert_ne!(player, 0);
    assert_eq!(title.call(COUNT, vec![0x1234]), INVALID);
    assert_eq!(title.call(COUNT, vec![player]), FAILED, "no source yet");
    assert_eq!(title.call(START, vec![player]), FAILED);
    assert_eq!(title.call(ACTIVE, vec![player]), 0);
    assert_eq!(title.add_source(player, "/app0/missing.mp4"), Ok(FAILED));
    assert_eq!(title.add_source(player, "/app0/movie.mp4"), Ok(0));
    assert_eq!(title.taken(), ["event 0x7702 2 streams 0x2"], "ready");
    assert_eq!(script.opened.lock().expect("opened")[0], movie);
    assert_eq!(title.add_source(player, "/app0/movie.mp4"), Ok(FAILED));

    assert_eq!(title.call(INFO, vec![player, 0, OUT]), 0);
    assert_eq!([title.half(OUT), title.half(OUT + 8)], [0, 16], "video");
    assert_eq!(title.half(OUT + 12), 16, "padded to macroblocks");
    assert_eq!(title.half(OUT + 16), 1.5f32.to_bits());
    assert_eq!(title.peek(OUT + 20, 4), b"eng\0");
    assert_eq!(title.word(OUT + 24), 100, "milliseconds");
    assert_eq!(title.call(INFO, vec![player, 1, OUT]), 0);
    assert_eq!([title.half(OUT), title.half(OUT + 8) & 0xffff], [1, 2]);
    assert_eq!([title.half(OUT + 12), title.half(OUT + 16)], [48_000, 0]);
    assert_eq!(title.call(INFO, vec![player, 2, OUT]), FAILED);
    assert_eq!(title.call(INFO, vec![player, 0, 0]), INVALID);
    assert_eq!(title.call(ACTIVE, vec![player]), 1, "ready");
    assert_eq!(title.call(START, vec![player]), FAILED, "nothing enabled");
    assert_eq!(title.call(ENABLE, vec![player, 0]), 0);
    assert_eq!(title.call(ENABLE, vec![player, 1]), 0);
    assert_eq!(title.call(ENABLE, vec![player, 5]), FAILED);

    title.set_clock(1000);
    assert_eq!(title.call(START, vec![player]), 0);
    let log = title.taken();
    assert_eq!(log[..2], ["texture 0x7700 0x100 0x180"; 2]);
    assert_eq!(log[2..10], ["allocate 0x7700 0x100 0x1000"; 8]);
    assert_eq!(log[10..], ["event 0x7702 3 streams 0x2"], "playing");
    assert_eq!(title.call(VIDEO, vec![player, 0]), 0, "no info");
    assert_eq!(title.call(VIDEO, vec![player, OUT]), 1);
    assert_eq!([title.word(OUT), title.word(OUT + 16)], [HEAP, 0]);
    assert_eq!([title.half(OUT + 24), title.half(OUT + 28)], [16, 16]);
    let mut row = vec![0u8, 1, 2, 3, 4, 5];
    row.resize(16, 0);
    assert_eq!(title.peek(HEAP, 16), row, "a luma row at the padded width");
    assert_eq!(title.peek(HEAP + 16, 2), [6, 7]);
    let mut chroma = vec![0x80u8; 6];
    chroma.resize(16, 0);
    assert_eq!(
        title.peek(HEAP + 256, 16),
        chroma,
        "after the padded height"
    );
    assert_eq!(
        title.peek(HEAP + 256 + 16, 7),
        [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0]
    );

    title.set_clock(1010);
    assert_eq!(
        title.call(VIDEO_EX, vec![player, OUT]),
        0,
        "33 ms: not heard yet"
    );
    assert_eq!(title.call(AUDIO, vec![player, OUT]), 1);
    assert_eq!([title.word(OUT), title.word(OUT + 16)], [HEAP + 0x400, 0]);
    assert_eq!(title.half(OUT + 24) & 0xffff, 2);
    assert_eq!([title.half(OUT + 28), title.half(OUT + 32)], [48_000, 4096]);
    assert_eq!(title.peek(HEAP + 0x400, 4), [0, 0, 1, 0]);
    assert_eq!(
        title.call(AUDIO, vec![player, OUT]),
        1,
        "the block's other 476 frames"
    );
    assert_eq!([title.word(OUT), title.word(OUT + 16)], [HEAP + 0x1400, 21]);
    assert_eq!(title.half(OUT + 32), 476 * 4);
    assert_eq!(title.peek(HEAP + 0x1400, 2), [0, 8], "sample 2048");
    assert_eq!(title.call(VIDEO_EX, vec![player, OUT]), 0, "heard 21 ms");
    assert_eq!(title.call(AUDIO, vec![player, OUT]), 1);
    assert_eq!(
        [title.word(OUT + 16), title.half(OUT + 32).into()],
        [31, 2400]
    );
    assert_eq!(title.call(AUDIO, vec![player, OUT]), 0, "the audio is over");
    assert_eq!(title.call(VIDEO_EX, vec![player, OUT]), 0, "10 ms played");
    title.set_clock(1040);
    assert_eq!(
        title.call(VIDEO_EX, vec![player, OUT]),
        1,
        "now by the clock"
    );
    assert_eq!([title.word(OUT), title.word(OUT + 16)], [HEAP + 0x200, 33]);
    let detail = |at: u64| title.half(OUT + 24 + at);
    assert_eq!(
        [detail(16), detail(24), detail(32), detail(36)],
        [30, 10, 12, 16]
    );
    assert_eq!(title.peek(OUT + 24 + 40, 3), [8, 8, 0]);
    assert_eq!(title.peek(HEAP + 0x200, 1), [32]);
    title.set_clock(1070);
    assert_eq!(title.call(VIDEO, vec![player, OUT]), 1);
    assert_eq!(
        [title.word(OUT), title.word(OUT + 16)],
        [HEAP, 66],
        "the ring"
    );
    assert_eq!(
        title.call(ACTIVE, vec![player]),
        0,
        "the last picture was taken"
    );
    assert_eq!(title.call(VIDEO, vec![player, OUT]), 0);
    assert_eq!(title.call(PAUSE, vec![player]), 0, "an ended movie pauses");
    assert!(title.taken().is_empty());

    assert_eq!(title.call(STOP, vec![player]), 0);
    let log = title.taken();
    assert_eq!(log[0], format!("free-texture 0x7700 {HEAP:#x}"));
    assert_eq!(log[2], format!("free 0x7700 {:#x}", HEAP + 0x400));
    assert_eq!(log[10..], ["event 0x7702 1 streams 0x2"], "stopped");
    assert_eq!(title.call(STOP, vec![player]), FAILED);
    assert_eq!(title.call(START, vec![player]), 0);
    assert_eq!(script.rewinds.load(Ordering::SeqCst), 1);
    assert_eq!(title.call(VIDEO, vec![player, OUT]), 1);
    assert_eq!(title.word(OUT + 16), 0, "from the first picture again");
    title.taken();
    assert_eq!(title.call(CLOSE, vec![player]), 0);
    assert_eq!(title.taken().len(), 10, "every buffer went back");
    assert_eq!(title.call(CLOSE, vec![player]), INVALID);
    assert_eq!(title.call(ACTIVE, vec![player]), 0);
}

#[test]
fn a_container_the_host_does_not_read_stops_by_name() {
    let script = Arc::new(Script {
        refuse: true,
        ..Script::default()
    });
    let root = folder("refuse", "movie.usm", b"CRID\0\0\0\0 a Sofdec stream");
    let title = Fixture::new(script, root, vec![]);
    let player = title.init(false, false, 2);
    let error = title
        .add_source(player, "/app0/movie.usm")
        .expect_err("refused");
    let text = format!("{error:?}");
    for part in ["/app0/movie.usm", "CRI Sofdec2 (USM)", "scripted refusal"] {
        assert!(text.contains(part), "{text}");
    }
}
