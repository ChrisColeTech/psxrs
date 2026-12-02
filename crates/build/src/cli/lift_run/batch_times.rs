//! The progress line for what the renderer's batches cost in an interval: for each reason they
//! ended, the GPU's own time for them and how long the CPU waited for them.

/// Reasons that ended no batch are left out. A GPU time that the device didn't measure says
/// so, and is never shown as 0 ms; one measured for only some batches says for how many.
pub(super) fn line(taken: &[gpu::BatchTimes]) -> String {
    let each = taken.iter().filter(|times| times.batches > 0).map(|times| {
        let gpu = times.gpu.as_millis();
        let gpu = match times.measured {
            0 => "GPU not measured".to_owned(),
            all if all == times.batches => format!("GPU {gpu} ms"),
            some => format!("GPU {gpu} ms for {some} of them"),
        };
        let (batches, reason, waited) = (times.batches, times.reason, times.waited.as_millis());
        format!("{batches} {reason}, {gpu}, waited {waited} ms")
    });
    let each = Some(each.collect::<Vec<_>>().join("; ")).filter(|each| !each.is_empty());
    let each = each.unwrap_or_else(|| "none".to_owned());
    format!("lift progress batch times: {each}\n")
}

#[cfg(test)]
#[path = "tests/batch_times.rs"]
mod tests;
