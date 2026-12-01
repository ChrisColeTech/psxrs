#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1` and `PSXRS_BATCH_SPEED=1`): how long a synthetic frame of small
//! draws takes on physical device 1, and where the time goes. It asserts nothing about speed
//! and doesn't predict a title's: its memory is in this process, and its textures are small.

#[path = "support/batch_scene.rs"]
mod batch;
#[path = "support/texture_scene.rs"]
mod scene;

use std::time::{Duration, Instant};

use batch::{Random, memory, steps, submit};
use gpu::{Host, HostOptions, take_phases};

/// Frames before the measured ones, which fill what is kept.
const WARM: usize = 5;
const FRAMES: usize = 40;

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

#[test]
fn how_long_a_synthetic_frame_takes() {
    let wanted = ["PSXRS_VULKAN", "PSXRS_BATCH_SPEED"];
    if wanted.iter().any(|name| std::env::var_os(name).is_none()) {
        return;
    }
    let host = Host::create(HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    for draws in [200, 300, 400] {
        let mut random = Random(u64::from(draws));
        let memory = memory(&mut random);
        let steps = steps(&mut random, draws, false);
        for _ in 0..WARM {
            submit(&host, &memory, &steps).expect("submit");
        }
        take_phases();
        let mut times: Vec<f64> = (0..FRAMES)
            .map(|_| {
                let start = Instant::now();
                submit(&host, &memory, &steps).expect("submit");
                milliseconds(start.elapsed())
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let (median, most) = (times[FRAMES / 2], times[FRAMES - 1]);
        let phases: Vec<String> = take_phases()
            .into_iter()
            .filter(|(_, count, _)| *count > 0)
            .map(|(name, count, time)| {
                let frames = FRAMES as f64;
                let (count, time) = (count as f64 / frames, milliseconds(time) / frames);
                format!("{name} {time:.2} ({count:.1})")
            })
            .collect();
        let phases = phases.join(", ");
        println!("{draws} draws: median {median:.2} ms, most {most:.2}; per frame: {phases}");
    }
}
