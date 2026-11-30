//! Opt-in (`PSXRS_DUMP_PS4_FOLDER`): the G13 measurement on a real folder dump. Adds W-BRINGUP's
//! relocation-target demand seeds (every dynamic relocation whose resolved target lies in an
//! executable segment, as `psxrs-bringup`'s uncommitted `relocated_code_roots` does) to the
//! production seeds, and compares the old bounding (next strong root only) with the new one.

use super::*;
use std::path::Path;

use crate::analysis::{demand, roots};
use crate::constants::SHN_UNDEF;
use crate::formats::parse;

fn relocation_targets(image: &ElfImage) -> Vec<u64> {
    image
        .dynamic
        .relocations
        .iter()
        .filter_map(|relocation| {
            let base = image
                .dynamic
                .symbols
                .get(relocation.symbol as usize)
                .filter(|symbol| symbol.section != SHN_UNDEF)
                .map_or(0, |symbol| symbol.value);
            base.checked_add_signed(relocation.addend.unwrap_or(0))
        })
        .filter(|target| image.executable_segment(*target).is_some())
        .collect()
}

/// The pre-G13 total: each demand root's instructions up to the next strong root only.
fn old_total(image: &ElfImage, data: &[u8], demand: &BTreeSet<u64>, strong: &BTreeSet<u64>) -> u64 {
    demand
        .iter()
        .map(|&root| {
            let analysis = cfg::analyze_function(image, data, root).unwrap();
            let end = bounds::demand_end(image, root, strong);
            analysis.code_extents.range(root..end).count() as u64
        })
        .sum()
}

#[test]
fn bringup_relocation_seeding_emits_each_demand_instruction_once() {
    let Ok(folder) = std::env::var("PSXRS_DUMP_PS4_FOLDER") else {
        return;
    };
    let source = package::open_executables(Path::new(&folder)).unwrap();
    let (mut old, mut new, mut unique, mut functions) = (0u64, 0u64, 0u64, 0usize);
    for file in &source.files {
        let image = parse(&file.path, &file.bytes).unwrap();
        let hash = crate::services::lift::hash(&file.bytes);
        let strong = cfg::analyze_strong(&image, &file.bytes, &roots::strong(&image))
            .unwrap()
            .functions;
        let mut seeds = demand::roots(&hash);
        seeds.extend(roots::legacy_init_roots(&image, &file.bytes));
        seeds.extend(relocation_targets(&image));
        let demand = demand_roots(&image, &file.bytes, seeds.clone(), &strong).unwrap();
        let found = discover(&image, &file.bytes, seeds, &strong).unwrap();
        let addresses: Vec<u64> = found
            .iter()
            .flat_map(|function| function.instructions.iter().map(|i| i.address))
            .collect();
        let distinct: BTreeSet<u64> = addresses.iter().copied().collect();
        let before = old_total(&image, &file.bytes, &demand, &strong);
        println!(
            "{}: demand roots {} functions {} old instructions {before} new {} unique {}",
            file.path,
            demand.len(),
            found.len(),
            addresses.len(),
            distinct.len()
        );
        assert_eq!(addresses.len(), distinct.len(), "{}", file.path);
        old += before;
        new += addresses.len() as u64;
        unique += distinct.len() as u64;
        functions += found.len();
    }
    println!(
        "total: demand functions {functions} old instructions {old} new {new} unique {unique}"
    );
}
