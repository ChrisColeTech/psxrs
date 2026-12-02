//! The progress line for where a PS5 title's buffers spent an interval (`gpu::Gfx10Times`).

/// Nothing when no PS5 buffer ended in the interval, so a PS4 title's lines are as they were.
/// Each part's time includes the parts named inside it (`gpu`'s `gfx10_times`).
pub(super) fn line(times: &gpu::Gfx10Times) -> String {
    if times.buffers.count == 0 {
        return String::new();
    }
    let ms = |spent: gpu::Gfx10Spent| spent.time.as_millis();
    let each =
        |spent: gpu::Gfx10Spent, name: &str| format!("{} {name} {} ms", spent.count, ms(spent));
    format!(
        "lift progress gfx10: {}, with {} (building {} ms, with {}, {} and {}; the device {} \
         ms), {}, {} and {}\n",
        each(times.buffers, "buffers"),
        each(times.draws, "draws"),
        ms(times.building),
        each(times.lookups, "module lookups"),
        each(times.compiles, "compiles"),
        each(times.code_reads, "code reads"),
        ms(times.device),
        each(times.waits, "waits on memory"),
        each(times.safe_waits, "safe-buffer waits"),
        each(times.flips, "flips"),
    ) + &reads(times)
}

/// What building read from guest memory, inside its time: each kind's reads, bytes and time.
fn reads(times: &gpu::Gfx10Times) -> String {
    let each = |spent: gpu::Gfx10Spent, name: &str| {
        let megabytes = spent.bytes as f64 / f64::from(1 << 20);
        let ms = spent.time.as_millis();
        format!("{} {name} {megabytes:.1} MB {ms} ms", spent.count)
    };
    format!(
        "lift progress gfx10 reads: {}, {}, {}, {}\n",
        each(times.buffer_reads, "buffers"),
        each(times.texture_reads, "textures"),
        each(times.fetch_reads, "formatted loads"),
        each(times.index_reads, "index lists"),
    )
}

#[cfg(test)]
#[path = "tests/gfx10_times.rs"]
mod tests;
