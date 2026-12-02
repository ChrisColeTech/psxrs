use std::time::Duration;

use super::line;

fn times(reason: &'static str, batches: u64, measured: u64, gpu: u64) -> gpu::BatchTimes {
    gpu::BatchTimes {
        reason,
        batches,
        measured,
        gpu: Duration::from_micros(gpu),
        waited: Duration::from_micros(gpu + 28_400),
    }
}

/// Each reason with batches: their count, the GPU's time and the CPU's wait. Reasons with none
/// are left out, an unmeasured GPU time is named, and a partly measured one says how much.
#[test]
fn batch_times_are_one_line() {
    let taken = [
        times("end of pipe", 54, 54, 612_300),
        times("wait", 0, 0, 0),
        times("full", 18, 0, 0),
        times("buffer end", 9, 8, 1_900),
    ];
    assert_eq!(
        line(&taken),
        "lift progress batch times: 54 end of pipe, GPU 612 ms, waited 640 ms; 18 full, GPU \
         not measured, waited 28 ms; 9 buffer end, GPU 1 ms for 8 of them, waited 30 ms\n"
    );
    let none = [times("wait", 0, 0, 0)];
    assert_eq!(line(&none), "lift progress batch times: none\n");
}
