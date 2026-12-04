//! The per-frame model the write-tracking bench prints (docs/waves/AUDIT-EXEC.md "P1"), from
//! Neptunia's measured frame: 3,087 looks a frame costing 5.36 ms (X9-PREPARE.md "Granted runs",
//! B2), with the look spans of BATCH.md S7c-1 (1 page 37.9 %, 2–4 17.8 %, 5–16 11.2 %, over
//! 1,024 1.0 %, the rest 32.1 %) mapped to the bench's run lengths 1, 4, 16, 256 and 1,024.

/// Looks per Neptunia frame (B2).
const LOOKS: f64 = 3_087.0;
/// Measured ms of those looks per frame (B2).
const LOOKS_MS: f64 = 5.36;
/// Share of looks per bench run length (`RUNS`: 1, 4, 16, 64, 256, 1024).
const SPAN_SHARE: [f64; 6] = [0.379, 0.178, 0.112, 0.0, 0.321, 0.010];
/// Dirty watched pages per frame the model is shown at.
const DIRTY: [f64; 6] = [30.0, 100.0, 300.0, 1_000.0, 3_000.0, 10_000.0];

fn weighted(costs: &[f64]) -> f64 {
    costs
        .iter()
        .zip(SPAN_SHARE)
        .map(|(cost, share)| cost * share)
        .sum()
}

/// `looks`, `checks` and `rearms` are ns per call at each run length; `fault` is ns.
pub(super) fn print(looks: &[f64], checks: &[f64], fault: f64, rearms: &[f64]) {
    let pull = LOOKS * weighted(looks) / 1e6;
    let check = LOOKS * weighted(checks) / 1e6;
    let per_page = (fault + rearms[0]) / 1e6;
    println!("model (Neptunia frame, {LOOKS} looks):");
    println!("  pull (today): bench {pull:.2} ms; measured in the title {LOOKS_MS} ms");
    println!(
        "  push: bitmap looks {check:.3} ms + dirty pages x {:.2} us",
        per_page * 1e3
    );
    for dirty in DIRTY {
        println!(
            "    {dirty} dirty pages: {:.2} ms",
            check + dirty * per_page
        );
    }
    let even = (LOOKS_MS - check) / per_page;
    println!("  break-even against the title's {LOOKS_MS} ms: {even:.0} dirty pages a frame");
}
