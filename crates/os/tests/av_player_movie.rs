//! Opt-in: one real movie through `libSceAvPlayer` and this machine's decoders, start to
//! end. `PSXRS_AVPLAYER_MOVIE=<file>` names it; `PSXRS_AVPLAYER_EXPECT=<pictures>,<width>,
//! <height>,<audio frames>` asserts what an independent probe (`ffprobe`) counted;
//! `PSXRS_AVPLAYER_DUMP=<file>` writes the first pictures as raw NV12 for a byte comparison;
//! `PSXRS_EVIDENCE=1` writes the summary under docs/waves/evidence.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod av_player_fixture;
#[allow(dead_code)]
mod support;

use std::fmt::Write as _;
use std::path::PathBuf;

use av_player_fixture::{Fixture, OUT};

const STEP_MS: u64 = 4;
const DUMPED_PICTURES: u64 = 24;
const EVIDENCE: &str = "../../docs/waves/evidence/x8-avplayer-movie.txt";

/// The picture a frame info at `OUT` describes, without its padding.
fn shown(title: &Fixture) -> (u32, u32, Vec<u8>) {
    let detail = |at: u64| title.half(OUT + 24 + at);
    let (padded_width, padded_height) = (detail(0), detail(4));
    let (width, height) = (padded_width - detail(24), padded_height - detail(32));
    let pitch = u64::from(detail(36));
    let address = title.word(OUT);
    let mut picture = Vec::new();
    for row in 0..u64::from(height) {
        picture.extend(title.peek(address + row * pitch, width as usize));
    }
    let chroma = address + pitch * u64::from(padded_height);
    for row in 0..u64::from(height.div_ceil(2)) {
        picture.extend(title.peek(chroma + row * pitch, width as usize));
    }
    (width, height, picture)
}

#[test]
fn a_real_movie_decodes_to_its_end_when_enabled() {
    let Some(movie) = std::env::var_os("PSXRS_AVPLAYER_MOVIE").map(PathBuf::from) else {
        return;
    };
    let folder = movie.parent().expect("the movie's folder").to_path_buf();
    let name = movie
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    let title = Fixture::new(os::host_decoders(), folder, vec![]);
    let player = title.init(false, false, 2);
    let started = std::time::Instant::now();
    assert_eq!(title.add_source(player, &format!("/app0/{name}")), Ok(0));
    let streams = title.call("hdTyRzCXQeQ", vec![player]);
    let mut report = format!(
        "W-X8 AvPlayer over this machine's decoders (Windows Media Foundation). \
         PSXRS_AVPLAYER_MOVIE=<file> PSXRS_AVPLAYER_EXPECT=<ffprobe's counts> cargo test \
         --release -p os --test av_player_movie -- --nocapture\nmovie: {name} ({} bytes)\n",
        movie.metadata().expect("size").len()
    );
    for stream in 0..streams {
        assert_eq!(title.call("d8FcbzfAdQw", vec![player, stream, OUT]), 0);
        let kind = ["video", "audio", "text", "unknown"][title.half(OUT) as usize];
        let (first, second) = (title.half(OUT + 8), title.half(OUT + 12));
        let duration = title.word(OUT + 24);
        writeln!(
            report,
            "stream {stream}: {kind} {first} {second}, {duration} ms"
        )
        .expect("line");
    }

    let (mut clock, mut pictures, mut audio_frames) = (0u64, 0u64, 0u64);
    let (mut size, mut times, mut dump) = ((0, 0), Vec::<u64>::new(), Vec::new());
    let dumped = std::env::var("PSXRS_AVPLAYER_DUMP_PICTURES")
        .map_or(DUMPED_PICTURES, |count| count.parse().expect("a count"));
    while title.call("UbQoYawOsfY", vec![player]) == 1 {
        while title.call("Wnp1OVcrZgk", vec![player, OUT]) == 1 {
            let channels = u64::from(title.half(OUT + 24) & 0xffff);
            audio_frames += u64::from(title.half(OUT + 32)) / (2 * channels);
        }
        if title.call("JdksQu8pNdQ", vec![player, OUT]) == 1 {
            let time = title.word(OUT + 16);
            let (width, height, picture) = shown(&title);
            assert!(
                pictures == 0 || size == (width, height),
                "one size throughout"
            );
            assert!(
                clock == 0 || time <= clock,
                "{time} ms handed out at {clock} ms"
            );
            size = (width, height);
            times.push(time);
            if pictures < dumped {
                dump.extend(picture);
            }
            pictures += 1;
        }
        clock += STEP_MS;
        title.set_clock(clock);
    }
    // a stream may time its last pictures out of their output order; it is counted, not judged
    let early = times.windows(2).filter(|pair| pair[1] < pair[0]).count();
    let gaps = times.windows(2).filter(|pair| pair[1] >= pair[0]);
    let gaps: Vec<u64> = gaps.map(|pair| pair[1] - pair[0]).collect();
    let (shortest, longest) = (gaps.iter().min(), gaps.iter().max());
    writeln!(report, "pictures timed before their predecessor: {early}").expect("line");
    writeln!(report, "pictures: {pictures}, each {} x {}", size.0, size.1).expect("line");
    let (first, last) = (
        times.first().expect("a picture"),
        times.last().expect("a picture"),
    );
    writeln!(
        report,
        "timestamps: {first} .. {last} ms, apart {shortest:?} .. {longest:?} ms"
    )
    .expect("line");
    writeln!(report, "audio frames: {audio_frames}").expect("line");
    let seconds = started.elapsed().as_secs_f64();
    writeln!(report, "decoded in {seconds:.1} s of calls").expect("line");
    print!("{report}");

    if let Some(expected) = std::env::var_os("PSXRS_AVPLAYER_EXPECT") {
        let expected: Vec<u64> = expected
            .to_string_lossy()
            .split(',')
            .map(|number| number.trim().parse().expect("a number"))
            .collect();
        let found = [pictures, size.0.into(), size.1.into(), audio_frames];
        assert_eq!(found[..], expected[..], "against the independent probe");
        writeln!(report, "verdict: equal to the expected {expected:?}").expect("line");
    }
    if let Some(path) = std::env::var_os("PSXRS_AVPLAYER_DUMP") {
        std::fs::write(path, &dump).expect("dump");
    }
    if std::env::var_os("PSXRS_EVIDENCE").is_some() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(EVIDENCE);
        std::fs::write(path, report).expect("evidence");
    }
    assert_eq!(title.call("NkJwDzKmIlw", vec![player]), 0);
}
