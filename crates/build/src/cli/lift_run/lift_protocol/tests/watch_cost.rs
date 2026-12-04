//! Opt-in (`PSXRS_LIFT_BENCH`, `--release`): what one write-watch report costs by the pages it
//! covers, with nothing written and with every 8th page written, through the same
//! `ProcessMemory::written` the tracker uses. A fixed cost per call against a cost per page says
//! how many pages of gap one report may cover before it costs more than a second call
//! (`WATCH_MERGE_GAP_PAGES`).

use std::time::Instant;

use super::{PAGE, ProcessMemory};

const PAGES: usize = 4096;
const CALLS: u32 = 2_000;

#[test]
fn a_reports_cost_by_its_pages_when_enabled() {
    if std::env::var_os("PSXRS_LIFT_BENCH").is_none() {
        return;
    }
    let memory = ProcessMemory::this_process().expect("handle");
    let base = crate::services::platform::watched_pages(PAGES);
    assert_ne!(base, 0);
    let mut written = Vec::with_capacity(PAGES);
    for dirty in [false, true] {
        for pages in [1usize, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096] {
            let size = pages * PAGE as usize;
            let mut total = std::time::Duration::ZERO;
            for _ in 0..CALLS {
                if dirty {
                    for page in (0..pages).step_by(8) {
                        memory
                            .write(base + (page as u64) * PAGE, &[1])
                            .expect("write");
                    }
                }
                let started = Instant::now();
                memory.written(base, size, &mut written).expect("report");
                total += started.elapsed();
            }
            let each = total.as_nanos() as f64 / f64::from(CALLS) / 1000.0;
            eprintln!("dirty {dirty}: {pages:5} pages, {each:7.3} us a report");
        }
    }
}
