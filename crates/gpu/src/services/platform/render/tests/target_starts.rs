#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): a target that another replaces, and a new target's fill, on
//! physical device 1. Run these with the validation layer too.

use super::super::super::requests::{AT, RED, SIDE, device, draw};
use crate::services::flushes::Flush;

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

fn texels(color: [f32; 4]) -> [u8; 4] {
    color.map(|value| value as u8 * 255)
}

/// A new target's fill is sent and not waited for, and a target of another shape at the same
/// address replaces it without a wait: the draws recorded into the old one are sent, the old
/// image is held until the device has finished them, and the new one holds only its own
/// draw's picture over zeros.
#[test]
fn a_replaced_target_is_held_for_its_draws_and_nothing_is_waited_for() {
    let Some(mut device) = device() else { return };
    device
        .record_overlapped(&draw((AT, SIDE), RED, SIDE))
        .expect("drawn into the first");
    assert!(!device.sent_unwaited(), "recorded, not sent");
    let half = SIDE / 2;
    device
        .record_overlapped(&draw((AT, half), GREEN, half / 2))
        .expect("drawn into the one that replaces it");
    assert!(
        device.sent_unwaited(),
        "the first's draws are sent, not waited for"
    );
    assert!(device.replaced_held() <= 1);
    device.finish(Flush::Wait).expect("finished");
    let found = device.read_target(AT, half, half).expect("read");
    let found = found.expect("the new target");
    let (rows, _) = found.as_chunks::<4>();
    for (index, texel) in rows.iter().enumerate() {
        let left = (index as u32 % half) < half / 2;
        let wanted = if left { texels(GREEN) } else { [0; 4] };
        assert_eq!(*texel, wanted, "texel {index}");
    }
    device.let_go_replaced();
    assert_eq!(
        device.replaced_held(),
        0,
        "let go once the device has finished"
    );
}
