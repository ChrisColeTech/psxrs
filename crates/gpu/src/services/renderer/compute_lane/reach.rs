//! Only the compiled module's constant load endpoints are immutable. The same module
//! may see different V# ranges even on consecutive attempts at one dispatch.

use std::sync::OnceLock;

use shader::{BoundMemory, DispatchModule};

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_LANE_REACH").is_ok_and(|value| value == "1"))
}

/// Keep the first matching range, capped at the load endpoint. Short ranges must
/// specialize again so that any now out-of-bounds loads stay guarded and read zero.
pub(in super::super) fn known_dwords(
    module: &DispatchModule,
    reach: Option<&[(u32, u32)]>,
    bindings: &[BoundMemory],
) -> Vec<(u32, u32)> {
    let length = |(binding, end)| {
        let bound = bindings.iter().find(|it| it.binding == binding)?;
        let dwords = u32::try_from(bound.range.bytes / 4).unwrap_or(u32::MAX);
        Some((binding, dwords.min(end)))
    };
    match reach {
        Some(plan) => plan.iter().copied().filter_map(length).collect(),
        None => module
            .constant_reach()
            .into_iter()
            .filter_map(length)
            .collect(),
    }
}
