use std::time::{Duration, Instant};

use super::{Kind, Rate, audio, phases};

#[test]
fn the_audio_devices_use_is_one_line() {
    let used = os::AudioUse {
        opened: 2,
        buffers: 940,
        silent: 11,
        empty: 3,
        milliseconds: 10_026,
    };
    assert_eq!(
        audio(&used),
        "lift progress audio: 2 devices opened so far; 940 buffers (11 silent), 10026 ms of \
         sound; 3 found their device with nothing left to play\n"
    );
}

#[test]
fn the_renderers_phases_are_one_line() {
    let taken = [
        ("programs", 12, Duration::from_micros(3_400)),
        ("draws", 12, Duration::from_millis(90)),
    ];
    assert_eq!(
        phases(&taken),
        "lift progress renderer: 12 programs 3 ms, 12 draws 90 ms\n"
    );
}

/// Submits and flips are counted apart, and each interval starts from nothing.
#[test]
fn a_line_covers_one_interval() {
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let took = Duration::from_millis;
    let mut rate = Rate::new(start);
    assert_eq!(rate.add(Kind::Submit, took(5), at(1)), None);
    assert_eq!(rate.add(Kind::Submit, took(20), at(9)), None);
    let line = rate.add(Kind::Flip, took(7), at(12));
    assert_eq!(
        line.as_deref(),
        Some("lift progress graphics: 2 submits took 25 ms and 1 flips 7 ms in 12000 ms\n")
    );
    assert_eq!(rate.add(Kind::Flip, took(1), at(13)), None);
    let next = rate.add(Kind::Flip, took(2), at(22));
    assert_eq!(
        next.as_deref(),
        Some("lift progress graphics: 0 submits took 0 ms and 2 flips 3 ms in 10000 ms\n")
    );
}
