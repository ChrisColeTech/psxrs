//! The lane path's offline census (docs/waves/W1c.md, the gate's first line). Opt-in: with
//! `PSXRS_DIAG_CENSUS_DIR` naming a folder of compute dumps (`PSXRS_DIAG_COMPUTE_DUMP`), each
//! program is compiled by the checked path and by the lane path, the lane module goes through
//! `spirv-val`, and every program the checked path takes must compile on the lane path. The
//! descriptors a record would read (`dispatch_reads`) are counted, with any it can't name.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{DescriptorKind, compile_dispatch, compile_lane, dispatch_reads};
use support::compute_dumps;

#[derive(Default, Debug)]
struct Counts {
    programs: u32,
    checked: u32,
    lane: u32,
    validated: u32,
    with_images: u32,
    lane_with_images: u32,
    recordable: u32,
}

#[test]
fn every_program_the_checked_path_takes_compiles_on_the_lane_path() {
    let Ok(dir) = std::env::var("PSXRS_DIAG_CENSUS_DIR") else {
        println!("skipped: set PSXRS_DIAG_CENSUS_DIR");
        return;
    };
    let mut counts = Counts::default();
    let mut missed = Vec::new();
    for dumped in compute_dumps::all(std::path::Path::new(&dir)) {
        counts.programs += 1;
        let reads = dispatch_reads(&dumped.binary, dumped.resources).expect("reads");
        let images = reads
            .iter()
            .filter(|it| matches!(it.kind, DescriptorKind::Image { .. }))
            .count();
        let unnamed = reads.iter().filter(|it| it.path.is_none()).count();
        counts.with_images += u32::from(images > 0);
        counts.recordable += u32::from(unnamed == 0);
        let checked = compile_dispatch(&dumped.binary).is_ok();
        counts.checked += u32::from(checked);
        let lane = match compile_lane(&dumped.binary) {
            Ok(module) => {
                counts.lane += 1;
                counts.lane_with_images += u32::from(images > 0);
                let words = module.words_to_validate();
                counts.validated += u32::from(support::spirv_val(words));
                format!("lane {} words", words.len())
            }
            Err(error) => {
                if checked {
                    missed.push(dumped.name.clone());
                }
                let text = error.to_string();
                format!("lane refuses: {}", &text[..text.len().min(120)])
            }
        };
        let name = &dumped.name;
        println!("{name} | {images} images, {unnamed} unnamed descriptors | {lane}");
    }
    println!("{counts:?}");
    assert!(
        missed.is_empty(),
        "the checked path takes, the lane path refuses: {missed:?}"
    );
    assert_eq!(counts.lane, counts.checked);
}
