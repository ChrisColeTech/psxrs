//! Opt-in (`PSXRS_HARVEST_BENCH=1`, run with `--release`): what one look's harvest costs over the
//! real shared block when every page is armed (the common answer, "unchanged"), by span.

use super::super::{Counts, Hot, harvest};
use crate::constants::track::ARMED;
use crate::services::platform::TrackBlock;

#[test]
fn harvest_cost_over_armed_pages() {
    if std::env::var_os("PSXRS_HARVEST_BENCH").is_none() {
        return;
    }
    let name = format!("Local\\psxrs-harvest-bench-{}", std::process::id());
    let block = TrackBlock::create(&name).expect("block");
    let first = 0x80_0000;
    (first..first + 4096).for_each(|page| block.set_page_bit(ARMED, page, true));
    let (mut hot, mut counts, mut written) = (Hot::default(), Counts::default(), Vec::new());
    for span in [1u64, 4, 16, 64, 256, 1024, 4096] {
        let calls = 20_000;
        let start = std::time::Instant::now();
        for _ in 0..calls {
            written.clear();
            let pages = first..=first + span - 1;
            harvest(&block, &mut hot, (0, pages), &mut written, &mut counts);
        }
        let ns = start.elapsed().as_secs_f64() * 1e9 / f64::from(calls);
        assert!(written.is_empty());
        println!("{span} pages: {ns:.0} ns a look");
    }
}
