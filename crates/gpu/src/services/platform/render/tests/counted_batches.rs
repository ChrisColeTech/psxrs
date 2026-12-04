#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): counted draws share a batch (P06). Each keeps its own exact
//! count, whatever else the batch holds, and the counts are there once the batch has finished.

use super::super::requests::{AT, RED, SIDE, device, draw};
use crate::services::flushes::Flush;

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
/// Counted draws in the batch.
const COUNTED: u32 = 7;

/// Seven counted draws of 1 to 7 columns, with normal draws between them (15 draws, within
/// one batch's `BATCH_DRAWS`): one batch, one submission, seven exact counts in their own
/// order. A count is taken once.
#[test]
fn counted_draws_finish_in_one_batch_with_their_own_counts() {
    let Some(mut device) = device() else { return };
    let whole = draw((AT, SIDE), RED, SIDE);
    device.record(&whole).expect("recorded");
    let mut tokens = Vec::new();
    for columns in 1..=COUNTED {
        let part = draw((AT, SIDE), GREEN, columns);
        tokens.push(device.record_counting(&part).expect("counted"));
        device.record(&whole).expect("recorded");
        assert_eq!(device.count(tokens[0]), None, "not finished yet");
    }
    assert!(
        device.batch.ended.is_empty(),
        "nothing ended while they were recorded"
    );
    let draws = 2 * COUNTED as usize + 1;
    assert!(draws <= crate::constants::BATCH_DRAWS);
    assert_eq!(device.batch.draws.len(), draws);
    device.finish(Flush::Alone).expect("finished");
    assert_eq!(device.batch.ended, [draws], "one submission");
    for (columns, token) in (1..=COUNTED).zip(tokens.clone()) {
        let wanted = u64::from(columns * SIDE);
        assert_eq!(device.count(token), Some(wanted), "{columns} columns");
    }
    assert_eq!(device.count(tokens[0]), None, "taken once");
}
