#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): each submitted batch's GPU time and the CPU's wait for it, on
//! physical device 1, whose queue family writes timestamps.

use std::time::Duration;

use super::RenderDevice;
use super::requests::{AT, RED, device, draw};
use crate::constants::BATCH_DRAWS;
use crate::services::batch_times::Timing;
use crate::services::flushes::Flush;

/// The most draws a batch holds without ending itself.
const MANY: usize = BATCH_DRAWS - 1;

/// A target large enough for each draw to take the GPU some time.
const LARGE: u32 = 1024;

/// Records `draws` draws over the whole large target as one batch, and answers its times.
fn batch(device: &mut RenderDevice, draws: usize) -> Timing {
    let whole = draw((AT, LARGE), RED, LARGE);
    for _ in 0..draws {
        device.record(&whole).expect("recorded");
    }
    let timed = device.batch.timed.len();
    device.finish(Flush::Wait).expect("finished");
    let [timing] = device.batch.timed[timed..] else {
        panic!("one batch timed")
    };
    timing
}

fn measured(timing: Timing) -> Duration {
    let wanted = "device 1's queue family writes timestamps";
    timing.gpu.expect(wanted)
}

/// A batch of many draws took the GPU some time, and no more than the CPU waited for it from
/// its submit. An empty finish submits nothing and times nothing.
#[test]
fn a_batchs_gpu_time_is_within_its_wait() {
    let Some(mut device) = device() else { return };
    let timing = batch(&mut device, MANY);
    let gpu = measured(timing);
    assert!(gpu > Duration::ZERO, "{timing:?}");
    assert!(gpu <= timing.waited, "{timing:?}");
    device.finish(Flush::Wait).expect("nothing to finish");
    device.finish(Flush::EndOfPipe).expect("nothing to finish");
    assert_eq!(device.batch.timed, [timing]);
    assert_eq!(device.batch.ended, [MANY]);
}

/// More draws take the GPU more time: a batch of many draws over a large target against one,
/// each after a batch that made the target and the pipeline.
#[test]
fn gpu_time_grows_with_draws() {
    let Some(mut device) = device() else { return };
    batch(&mut device, 1);
    let one = measured(batch(&mut device, 1));
    let many = measured(batch(&mut device, MANY));
    assert!(many > one, "one draw {one:?}, {MANY} draws {many:?}");
    println!("one draw {one:?}, {MANY} draws {many:?}");
}
