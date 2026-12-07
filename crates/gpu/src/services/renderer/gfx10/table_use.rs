//! What a bindless table of T#s holds, for its first sight (`resource_tables.rs`): how many
//! T#s aren't zeros, how many of those differ, how many surfaces they show and those surfaces'
//! memory: what the device's first use makes; and why any can't be sized, or made as a kept
//! table's entry (`resource_textures::entry_refused`), with how many each.

use std::collections::{HashMap, HashSet};

use super::dispatch_images::image_memory;
use crate::services::renderer::request::{TableEntry, TableUse};

thread_local! {
    /// The program whose resources are being bound, for `owed`'s line (`stage.rs` names it).
    static PROGRAM: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Names the program whose tables are bound next.
pub(super) fn binding(program: String) {
    PROGRAM.with_borrow_mut(|it| *it = program);
}

/// A use that changes this many entries or more is logged with its cost.
const LOGGED_CHANGES: usize = 64;

/// The textures a use read for new T#s: their time, count and bytes; and those left pending.
pub(super) type Read = (std::time::Duration, usize, usize, usize);

/// The renderer's half of a first use or a large change: its textures read (the device's half
/// is `table_apply.rs`'s line).
pub(super) fn logged(used: &TableUse, started: std::time::Instant, textures: Read) {
    if used.changes.len() < LOGGED_CHANGES {
        return;
    }
    let took = started.elapsed().as_secs_f64() * 1e3;
    let (address, count) = (used.key.address, used.changes.len());
    let (spent, new, bytes, pending) = textures;
    let (spent, mib) = (spent.as_secs_f64() * 1e3, bytes as f64 / f64::from(1 << 20));
    eprintln!(
        "kept table at {address:#x}: {count} changes read in {took:.1} ms, of which {new} new \
         textures ({mib:.1} MiB) read in {spent:.1} ms, {pending} left pending"
    );
}

/// An entry of the program's kind that no rule builds yet: the null image until it is built
/// (lead, 2026-12-06: owed work, counted at first sight). Named once, by its words.
pub(super) fn owed((table, element): (u64, u32), words: [u32; 8], reason: &str) -> TableEntry {
    static NAMED: std::sync::Mutex<Vec<[u32; 8]>> = std::sync::Mutex::new(Vec::new());
    let first = NAMED.lock().is_ok_and(|mut named| {
        let new = !named.contains(&words);
        new.then(|| named.push(words));
        new
    });
    if first {
        let program = PROGRAM.with_borrow(Clone::clone);
        eprintln!(
            "kept table at {table:#x}: entry {element} ({words:08x?}) is null until built, \
             program {program}: {reason}"
        );
    }
    TableEntry::Null
}

/// The most reasons of one kind a count names.
const REASONS: usize = 6;

/// Each reason with how many T#s give it and the first one's words, the most first; a reason
/// is told apart without its address.
fn tally(words: &[[u32; 8]], reason: impl Fn([u32; 8]) -> Option<String>) -> (u32, String) {
    let mut found: HashMap<String, (u32, [u32; 8])> = HashMap::new();
    for words in words {
        if let Some(reason) = reason(*words) {
            let cut = [" at 0x", ", with the words", " with the words"];
            let general = (cut.iter()).fold(reason.as_str(), |it, cut| {
                it.split(cut).next().unwrap_or_default()
            });
            let general = general.to_owned();
            found.entry(general).or_insert((0, *words)).0 += 1;
        }
    }
    let all = found.values().map(|(count, _)| count).sum();
    let mut found: Vec<_> = found.into_iter().collect();
    found.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    let named: Vec<String> = (found.iter().take(REASONS))
        .map(|(reason, (count, words))| format!("{count}: {reason} (first {words:08x?})"))
        .collect();
    (all, named.join("; "))
}

/// The table's T#s, 32 bytes each, counted; `refused` says why one of the program's kind has
/// no entry, `other` whether one is of another kind (the null image by design).
pub(super) fn counted(
    bytes: &[u8],
    (refused, other): (
        impl Fn([u32; 8]) -> Option<String>,
        impl Fn([u32; 8]) -> bool,
    ),
) -> String {
    let used = bytes
        .as_chunks::<32>()
        .0
        .iter()
        .filter(|it| **it != [0; 32]);
    let distinct: HashSet<&[u8; 32]> = used.clone().collect();
    let words: Vec<[u32; 8]> = (distinct.iter())
        .map(|entry| {
            std::array::from_fn(|index| {
                let at = index * 4;
                u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]])
            })
        })
        .collect();
    // Each surface by its address, with the most bytes any T# of it covers.
    let mut surfaces: HashMap<u64, u64> = HashMap::new();
    for words in &words {
        if let Ok((texture, bytes, _)) = image_memory(*words) {
            let held = surfaces.entry(texture.address).or_default();
            *held = (*held).max(bytes);
        }
    }
    let total: u64 = surfaces.values().sum();
    let mib = total as f64 / f64::from(1 << 20);
    let (not_sized, why) = tally(&words, |it| image_memory(it).err().map(|e| e.to_string()));
    let (not_made, refusals) = tally(&words, refused);
    let others = words.iter().filter(|it| other(**it)).count();
    format!(
        "{} not zeros, {} different, {} surfaces of {mib:.1} MiB, {not_sized} not sized [{why}], \
         {others} of another kind (null), {not_made} of its kind with no entry as memory (null \
         until built unless a target) [{refusals}]",
        used.count(),
        distinct.len(),
        surfaces.len(),
    )
}
