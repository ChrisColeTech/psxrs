use std::time::Duration;

use super::line;

fn spent(count: u64, ms: u64) -> gpu::Gfx10Spent {
    gpu::Gfx10Spent {
        count,
        time: Duration::from_millis(ms),
    }
}

/// An interval with no PS5 buffer adds nothing, so a PS4 title's lines don't change.
#[test]
fn no_buffers_no_line() {
    assert_eq!(line(&gpu::Gfx10Times::default()), "");
}

/// Every part is named with its count and time, the nested ones inside their own.
#[test]
fn the_line_names_every_part() {
    let times = gpu::Gfx10Times {
        buffers: spent(90, 9_000),
        draws: spent(4_500, 8_000),
        building: spent(4_500, 6_000),
        compiles: spent(9_000, 5_500),
        code_reads: spent(9_000, 300),
        device: spent(4_400, 1_900),
        waits: spent(90, 12),
        safe_waits: spent(90, 3),
        flips: spent(90, 40),
        lookups: spent(9_000, 20),
    };
    assert_eq!(
        line(&times),
        "lift progress gfx10: 90 buffers 9000 ms, with 4500 draws 8000 ms (building 6000 ms, \
         with 9000 module lookups 20 ms, 9000 compiles 5500 ms and 9000 code reads 300 ms; the \
         device 1900 ms), 90 waits on memory 12 ms, 90 safe-buffer waits 3 ms and 90 flips 40 \
         ms\n"
    );
}
