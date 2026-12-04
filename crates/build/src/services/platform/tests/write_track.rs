//! Opt-in measurements of guest-memory tracking: the docs/09 §6.2 program-watch sweep
//! (`PSXRS_WATCH_SWEEP`), and behind docs/12 F2 and F3 (docs/waves/AUDIT-EXEC.md) the
//! write-tracking bench (`PSXRS_WRITE_TRACK_BENCH`), the runner side it starts, its per-frame
//! model, and the guest-section facts (`PSXRS_SECTION_SPIKE`).

#[cfg(test)]
#[path = "watch_sweep.rs"]
mod watch_sweep;

#[cfg(test)]
#[path = "write_track_bench.rs"]
mod bench;
#[cfg(test)]
#[path = "write_track_child.rs"]
mod child;
#[cfg(test)]
#[path = "write_track_measure.rs"]
mod measure;
#[cfg(test)]
#[path = "write_track_model.rs"]
mod model;
#[cfg(test)]
#[path = "guest_section.rs"]
mod section;
