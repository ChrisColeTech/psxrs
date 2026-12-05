//! What the launcher reads in psxrs-build's output (docs/03 §3): its progress lines and its result.

use crate::constants::engine as e;

/// A progress line: (label, done, total), from `@progress\t<stage>\t<done>\t<total>`.
pub fn progress(line: &str) -> Option<(String, i64, i64)> {
    let rest = line.strip_prefix("@progress\t")?;
    let parts: Vec<&str> = rest.split('\t').collect();
    let stage = parts.first().copied().unwrap_or("");
    let label = e::STAGES
        .iter()
        .find(|(s, _)| *s == stage)
        .map_or(stage, |(_, l)| *l);
    let n = |i: usize| {
        parts
            .get(i)
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    };
    Some((label.to_string(), n(1), n(2)))
}

/// `@result\terror\t<reason>`: the reason psxrs-build gave for a failed build or relink.
pub fn result_error(line: &str) -> Option<&str> {
    line.strip_prefix("@result\terror\t").map(str::trim)
}
