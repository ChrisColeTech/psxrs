use std::time::{Duration, Instant};

use super::audio::lines as audio;
use super::{
    Kind, Rate, batches, draw_buffers, host_imports, new_targets, phases, spread, stream_copies,
};

/// Reasons that ended no batch are left out, and an interval with none says so.
#[test]
fn the_batches_reasons_are_one_line() {
    let taken = [("end of pipe", 11, 290), ("wait", 0, 0), ("full", 1, 128)];
    assert_eq!(
        batches(&taken),
        "lift progress batches ended by: 11 end of pipe (290 draws), 1 full (128 draws)\n"
    );
    assert_eq!(
        batches(&[("wait", 0, 0)]),
        "lift progress batches ended by: none\n"
    );
}

#[test]
fn new_targets_and_draw_buffers_are_one_line_each() {
    let made = gpu::NewTargets {
        made: 3,
        replaced: 1,
        time: Duration::from_micros(2_500),
    };
    assert_eq!(
        new_targets(&made),
        "lift progress new targets: 3 made, 1 of them in another's place, 2 ms\n"
    );
    let used = gpu::DrawBuffers {
        made: 10,
        made_bytes: 40 << 20,
        made_time: Duration::from_millis(7),
        freed: 9,
        freed_bytes: (36 << 20) + (1 << 19),
        freed_time: Duration::from_millis(1),
    };
    assert_eq!(
        draw_buffers(&used),
        "lift progress draw buffers: 10 made, 40.0 MB, 7 ms; 9 freed, 36.5 MB, 1 ms\n"
    );
    let copies = gpu::StreamCopies {
        uploaded: 4,
        bytes: 3 << 19,
        time: Duration::from_micros(2_900),
    };
    assert_eq!(
        stream_copies(&copies),
        "lift progress kept stream copies: 4 uploaded, 1.5 MB, 2 ms\n"
    );
    let held = gpu::HostImports {
        live: 3,
        bytes: 5 << 19,
        most_bytes: 3 << 20,
    };
    assert_eq!(
        host_imports(&held),
        "lift progress host imports: 3 live, 2.5 MB; most 3.0 MB\n"
    );
}

#[test]
fn the_audio_devices_use_is_one_line() {
    let used = os::AudioUse {
        opened: 2,
        buffers: 940,
        silent: 11,
        empty: 3,
        milliseconds: 10_026,
        ports: vec![
            os::PortUse {
                device: 1,
                buffers: 470,
                underruns: 3,
                underruns_total: 5,
                depth_max: 2,
                depth_sum: 920,
                drift: Some(-57_330),
                drift_min: Some(-57_330),
                drift_max: Some(-21),
                closed: false,
            },
            os::PortUse {
                device: 2,
                buffers: 1,
                closed: true,
                ..os::PortUse::default()
            },
        ],
    };
    assert_eq!(
        audio(&used),
        "lift progress audio: 2 devices opened so far; 940 buffers (11 silent), 10026 ms of \
         sound; 3 found their device with nothing left to play\n\
         lift progress audio device 1: 470 buffers, 3 underruns (5 since open), queue depth max \
         2 mean 1.96, drift -57.3 ms (interval -57.3 ms to -0.0 ms)\n\
         lift progress audio device 2: 1 buffers, 0 underruns (0 since open), queue depth max \
         0 mean 0.00, drift unknown (interval unknown to unknown), closed\n"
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
    let none = || -> (u64, Duration) { panic!("PS5 buffers asked for before the interval ended") };
    assert!(rate.add(Kind::Submit, took(5), at(1), none).is_none());
    assert!(rate.add(Kind::Submit, took(20), at(9), none).is_none());
    let line = rate.add(Kind::Flip, took(7), at(12), || (0, Duration::ZERO));
    assert_eq!(
        line.as_ref().map(|(text, _)| text.as_str()),
        Some(
            "lift progress graphics: 2 submits took 25 ms and 1 flips 7 ms in 12000 ms; no \
             frame times\n"
        )
    );
    // The first of these frames began in the interval before.
    assert!(rate.add(Kind::Flip, took(1), at(13), none).is_none());
    let next = rate.add(Kind::Flip, took(2), at(22), || (0, Duration::ZERO));
    assert_eq!(
        next.as_ref().map(|(text, _)| text.as_str()),
        Some(
            "lift progress graphics: 0 submits took 0 ms and 2 flips 3 ms in 10000 ms; 2 frame \
             times: least 1000.0 ms, median 1000.0 ms, 95% 9000.0 ms, most 9000.0 ms\n"
        )
    );
}

/// A PS5 title's command buffers are its submits: zero means none were made, not that the PS5
/// path is uncounted (docs/09 §7.3).
#[test]
fn ps5_command_buffers_are_counted_as_submits() {
    let start = Instant::now();
    let mut rate = Rate::new(start);
    let ps5 = || (590, Duration::from_millis(8_582));
    let line = rate.add(
        Kind::Flip,
        Duration::from_millis(3),
        start + Duration::from_secs(10),
        ps5,
    );
    assert_eq!(
        line.as_ref().map(|(text, _)| text.as_str()),
        Some(
            "lift progress graphics: 590 submits (590 of them PS5 command buffers) took 8582 ms \
             and 1 flips 3 ms in 10000 ms; no frame times\n"
        )
    );
}

/// The spread of twenty frames: one slow frame is the most and not the 95th percentile.
#[test]
fn a_spread_is_by_nearest_rank() {
    let mut frames: Vec<_> = (1..20).rev().map(Duration::from_millis).collect();
    frames.push(Duration::from_micros(500_500));
    assert_eq!(
        spread(frames),
        "20 frame times: least 1.0 ms, median 10.0 ms, 95% 19.0 ms, most 500.5 ms"
    );
    let one = spread(vec![Duration::from_millis(7)]);
    assert_eq!(
        one,
        "1 frame times: least 7.0 ms, median 7.0 ms, 95% 7.0 ms, most 7.0 ms"
    );
}
