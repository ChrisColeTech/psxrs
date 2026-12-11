use std::time::Duration;

use super::elapsed;

/// Ticks become nanoseconds by the period, bits above the valid ones are ignored, and a
/// counter that wrapped between the two still gives the time between them.
#[test]
fn ticks_are_masked_wrapped_and_scaled() {
    assert_eq!(elapsed([100, 1_100], 64, 1.0), Duration::from_nanos(1_000));
    assert_eq!(elapsed([100, 1_100], 64, 0.5), Duration::from_nanos(500));
    let junk = 0xab << 48;
    assert_eq!(elapsed([junk | 10, 30], 48, 2.0), Duration::from_nanos(40));
    let top = (1 << 36) - 5;
    assert_eq!(elapsed([top, 5], 36, 1.0), Duration::from_nanos(10));
    assert_eq!(elapsed([u64::MAX - 1, 3], 64, 1.0), Duration::from_nanos(5));
}

/// Opt-in (`PSXRS_VULKAN=1`): a hundred `Commands` at once, First Light's count, take their
/// queries from as few pools as hold them (two on macOS, where a pool each ran the device
/// out of counter sample buffers and MoltenVK logged an error for each one past them;
/// FAULT-FL). The first and the last still measure a submit's device time, and the pools go
/// when their `Commands` do.
#[test]
#[allow(clippy::expect_used)]
fn many_commands_share_timestamp_pools_and_each_measures() {
    use crate::constants::timestamps::PAIRS as TIMESTAMP_PAIRS;
    use crate::services::platform::context::Context;
    use crate::services::platform::resources::Commands;
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = std::sync::Arc::new(Context::create_selected().expect("device"));
    let mut all: Vec<Commands> = (0..100)
        .map(|_| Commands::create(&context).expect("commands"))
        .collect();
    let pools = context.timestamps.pools();
    if pools == 0 {
        return; // The queue family writes no timestamps.
    }
    assert_eq!(pools, 100_usize.div_ceil(TIMESTAMP_PAIRS as usize));
    for at in [0, 99, 0] {
        let commands = all.get_mut(at).expect("commands");
        commands.run(None, None, |_| Ok(())).expect("a submit");
        let timing = commands.take_timing().expect("its times");
        assert!(timing.gpu.is_some(), "commands {at} read their two queries");
    }
    drop(all);
    assert_eq!(context.timestamps.pools(), 0);
}
