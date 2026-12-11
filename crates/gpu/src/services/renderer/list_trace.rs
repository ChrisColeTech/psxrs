//! **Diagnostic, never for play.** With `PSXRS_DIAG_DRAW_TRACE`, a copied buffer is also read
//! as First Light's tiled light lists (`docs/waves/M7.md` §26): 16-bit light numbers, 128 to a
//! 16x16-pixel tile, each tile holding two lists that `0xffff` ends. And each batch's own GPU
//! time is printed after its draws' lines.

use crate::constants::draw_trace::{DRAW_TRACE_STORAGE_WORDS, LIST_END, LIST_TILE_ENTRIES};
use crate::services::batch_times::Timing;

/// The buffer as light lists: its ends, the tiles with none (where the first is, and the last
/// tile with one), and the entries a pixel program's walk of a tile's two lists reads.
pub(super) fn lists(bytes: &[u8]) -> String {
    let halves: Vec<u16> = (bytes.as_chunks::<2>().0.iter())
        .map(|half| u16::from_le_bytes(*half))
        .collect();
    let ends = halves.iter().filter(|half| **half == LIST_END).count();
    let closed = |tile: &[u16]| tile.contains(&LIST_END);
    let tiles = || halves.chunks(LIST_TILE_ENTRIES);
    let open = tiles().filter(|tile| !closed(tile)).count();
    let first_open = tiles().position(|tile| !closed(tile));
    let last_closed = tiles().rposition(closed);
    let end_after = |from: usize| halves.get(from..)?.iter().position(|h| *h == LIST_END);
    let walks: Vec<usize> = (0..halves.len() / LIST_TILE_ENTRIES)
        .map(|tile| tile * LIST_TILE_ENTRIES)
        .filter(|start| closed(&halves[*start..*start + LIST_TILE_ENTRIES]))
        .filter_map(|start| {
            let first = end_after(start)?;
            Some(first + end_after(start + first + 1)? + 2)
        })
        .collect();
    let most = walks.iter().max().copied().unwrap_or(0);
    let mean = walks.iter().sum::<usize>() / walks.len().max(1);
    format!(
        "ends {ends} open {open} first open {first_open:?} last closed {last_closed:?} \
         walk mean {mean} most {most}"
    )
}

/// Prints a batch's own GPU time when draws are traced: with `PSXRS_DIAG_DRAW_ALONE`, one
/// draw's time.
pub(crate) fn batch(timing: &Timing) {
    if super::draw_trace::traced()
        && let Some(gpu) = timing.gpu
    {
        eprintln!("draw trace batch gpu {:.3} ms", gpu.as_secs_f64() * 1000.0);
    }
}

/// A traced draw's texture: its shape and format, then its leading words as `live` prints them.
pub(super) fn texture(
    binding: u32,
    texture: &crate::model::descriptors::Texture,
    memory: &dyn os::GuestAccess,
) {
    if !super::draw_trace::traced() {
        return;
    }
    let t = texture;
    eprintln!(
        "draw trace texture {binding}: {:#x} {}x{} format {}/{} channels {:?} tile {} kind {}",
        t.address,
        t.width,
        t.height,
        t.data_format,
        t.number_format,
        t.channels,
        t.tile_mode,
        t.kind
    );
    live(binding, (t.address, 64), memory);
}

/// A traced draw's buffer bound from live guest memory: its address and leading words as they
/// stand when the draw is recorded, printed before the draw's line.
pub(super) fn live(binding: u32, (address, count): (u64, u64), memory: &dyn os::GuestAccess) {
    if !super::draw_trace::traced() {
        return;
    }
    let length = usize::try_from(count).unwrap_or(usize::MAX) / 4 * 4;
    let mut bytes = vec![0u8; length.min(DRAW_TRACE_STORAGE_WORDS * 16)];
    let read = memory.read(address, &mut bytes);
    let words: Vec<String> = (bytes.as_chunks::<4>().0.iter())
        .map(|word| format!("{:08x}", u32::from_le_bytes(*word)))
        .collect();
    let words = read.map_or_else(|error| error.to_string(), |()| words.join(" "));
    eprintln!("draw trace live {binding}: {address:#x} [{words}]");
}
