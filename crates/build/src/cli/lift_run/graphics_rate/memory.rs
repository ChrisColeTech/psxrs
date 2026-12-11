//! The memory parts of a progress line: render targets, draw-data buffers and kept-stream
//! copies made in the interval.

/// The render targets made in the same interval, zeros included.
pub(super) fn new_targets(made: &gpu::NewTargets) -> String {
    format!(
        "lift progress new targets: {} made, {} of them in another's place, {} ms\n",
        made.made,
        made.replaced,
        made.time.as_millis()
    )
}

/// The draw-data buffers made and freed in the same interval.
pub(super) fn draw_buffers(used: &gpu::DrawBuffers) -> String {
    let megabytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
    format!(
        "lift progress draw buffers: {} made, {:.1} MB, {} ms; {} freed, {:.1} MB, {} ms\n",
        used.made,
        megabytes(used.made_bytes),
        used.made_time.as_millis(),
        used.freed,
        megabytes(used.freed_bytes),
        used.freed_time.as_millis()
    )
}

/// The guest memory the device holds imported, and the most it held in the interval.
pub(super) fn host_imports(held: &gpu::HostImports) -> String {
    let megabytes = |bytes: u64| bytes as f64 / f64::from(1 << 20);
    format!(
        "lift progress host imports: {} live, {:.1} MB; most {:.1} MB\n",
        held.live,
        megabytes(held.bytes),
        megabytes(held.most_bytes)
    )
}

/// The device's copies of kept streams uploaded in the same interval (BATCH.md, W-BATCH (c)).
pub(super) fn stream_copies(copies: &gpu::StreamCopies) -> String {
    let megabytes = copies.bytes as f64 / f64::from(1 << 20);
    format!(
        "lift progress kept stream copies: {} uploaded, {megabytes:.1} MB, {} ms\n",
        copies.uploaded,
        copies.time.as_millis()
    )
}
