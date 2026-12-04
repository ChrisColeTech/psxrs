use std::time::Duration;

use super::line;

fn spent(count: u64, ms: u64) -> gpu::Gfx10Spent {
    gpu::Gfx10Spent {
        count,
        time: Duration::from_millis(ms),
        bytes: 0,
    }
}

fn read(count: u64, ms: u64, bytes: u64) -> gpu::Gfx10Spent {
    gpu::Gfx10Spent {
        bytes,
        ..spent(count, ms)
    }
}

/// An interval with no PS5 buffer adds nothing, so a PS4 title's lines don't change.
#[test]
fn no_buffers_no_line() {
    let repeats = gpu::Gfx10Textures {
        reads: 3,
        same_draw: 1,
        same_buffer: 1,
    };
    assert_eq!(line(&gpu::Gfx10Times::default(), &repeats), "");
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
        buffer_reads: read(6_000, 2_000, 3 << 30),
        texture_reads: read(1_000, 900, 1 << 29),
        fetch_reads: read(4_500, 50, 3 << 19),
        index_reads: read(4_000, 10, 0),
        vertex_stages: spent(4_500, 3_000),
        pixel_stages: spent(4_400, 2_000),
        vertex_parts: [
            spent(4_500, 450),
            spent(4_500, 90),
            spent(4_500, 900),
            spent(4_500, 1_000),
            spent(4_500, 450),
            spent(0, 0),
            spent(4_500, 45),
        ],
    };
    let repeats = gpu::Gfx10Textures {
        reads: 1_000,
        same_draw: 120,
        same_buffer: 700,
    };
    assert_eq!(
        line(&times, &repeats),
        "lift progress gfx10: 90 buffers 9000 ms, with 4500 draws 8000 ms (building 6000 ms, \
         with 4500 vertex stages 3000 ms, 4400 pixel stages 2000 ms, 9000 module lookups 20 ms, \
         9000 compiles 5500 ms and 9000 code reads 300 ms; the device 1900 ms), 90 waits on \
         memory 12 ms, 90 safe-buffer waits 3 ms and 90 flips 40 ms\nlift progress gfx10 \
         vertex stage: 4500 program 450 ms (100 us), 4500 fetch plan 90 ms (20 us), 4500 module \
         900 ms (200 us), 4500 bound 1000 ms (222 us), 4500 relink 450 ms (100 us), 0 geometry 0 \
         ms (0 us), 4500 fetch decode (in the plan) 45 ms (10 us)\nlift progress gfx10 reads: 6000 buffers 3072.0 MB 2000 ms, 1000 textures 512.0 MB \
         900 ms, 4500 formatted loads 1.5 MB 50 ms, 4000 index lists 0.0 MB 10 ms\nlift \
         progress gfx10 textures: 1000 reads, 120 of them again in the same draw and 700 again \
         in another draw of the same buffer\n"
    );
}
