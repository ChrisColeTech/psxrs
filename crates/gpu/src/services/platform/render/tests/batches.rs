#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): what each batch holds and when it ends, on physical device 1.
//! Run these with the validation layer too: it reports anything destroyed while it's in use.

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, device, draw};
use crate::constants::{BATCH_DRAWS, DRAW_CHUNK_BYTES, FULL_DRAW_BYTES};
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::kept::Kept;
use crate::services::renderer::request::Bound;

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// The target's texels are the colours of its columns before `right` and after it.
fn shows(device: &mut RenderDevice, side: u32, (before, right): ([f32; 4], u32), after: [f32; 4]) {
    let found = device.read_target(AT, side, side).expect("read");
    let found = found.expect("a drawn target");
    let texels = found.as_chunks::<4>().0;
    assert_eq!(texels.len() as u32, side * side);
    for (index, texel) in (0..).zip(texels) {
        let wanted = if index % side < right { before } else { after };
        assert_eq!(*texel, wanted.map(|value| value as u8 * 255), "{index}");
    }
}

/// **A counted draw never shares a batch**: what was recorded before it is finished first, and
/// it is finished before anything after it is recorded. Its count is its own. Normal draws
/// make no query.
#[test]
fn a_counted_draw_is_alone_in_its_batch() {
    let Some(mut device) = device() else { return };
    let whole = draw((AT, SIDE), RED, SIDE);
    for _ in 0..3 {
        device.record(&whole).expect("recorded");
    }
    let held = &device.batch.draws;
    assert_eq!(held.len(), 3);
    let queries = |it: &super::DrawObjects| it.samples.is_some() || it.rectangles.is_some();
    assert!(!held.iter().any(queries));
    assert!(device.batch.ended.is_empty());

    let part = draw((AT, SIDE), GREEN, 10);
    let passed = device.draw_counting(&part).expect("counted");
    assert_eq!(passed, Some(u64::from(10 * SIDE)));
    assert_eq!(device.batch.ended, [3, 1]);
    assert!(!device.batch.is_open(), "it has finished");
    device.record(&whole).expect("recorded");
    device.record(&part).expect("recorded");
    device.draw(&part).expect("alone");
    assert_eq!(device.batch.ended, [3, 1, 2, 1]);
    let again = device.draw_counting(&whole).expect("counted");
    assert_eq!(again, Some(u64::from(SIDE * SIDE)));
    assert_eq!(device.draw_counting(&part).expect("counted"), passed);
    assert_eq!(device.batch.ended, [3, 1, 2, 1, 1, 1]);
    device.finish(Flush::Wait).expect("nothing to finish");
    assert_eq!(device.batch.ended.len(), 6);
    shows(&mut device, SIDE, (GREEN, 10), RED);
}

/// A full batch ends by itself. A target that takes another's place ends the one that used
/// the old image, and a kept pipeline that is let go lives until its batch has finished.
#[test]
fn full_batches_replaced_targets_and_full_caches() {
    let Some(mut device) = device() else { return };
    device.held.pipelines = Kept::new(1);
    let draws = [draw((AT, SIDE), RED, SIDE), draw((AT, SIDE), GREEN, 20)];
    for index in 0..BATCH_DRAWS + 2 {
        device.record(&draws[index % 2]).expect("recorded");
    }
    assert_eq!(device.batch.ended, [BATCH_DRAWS]);
    assert_eq!(device.batch.draws.len(), 2);
    shows(&mut device, SIDE, (GREEN, 20), RED);
    assert_eq!(device.batch.ended, [BATCH_DRAWS, 2]);

    device.record(&draws[0]).expect("recorded");
    let smaller = draw((AT, SIDE / 2), GREEN, SIDE / 2);
    device.record(&smaller).expect("recorded");
    assert_eq!(device.batch.ended, [BATCH_DRAWS, 2, 1]);
    shows(&mut device, SIDE / 2, (GREEN, SIDE / 2), GREEN);
}

/// **Full batches make no new draw buffer after the first.** Each draw's indices are just over
/// half a chunk, so it takes a chunk of its own and leaves the rest unused: the chunks a batch
/// takes grow twice as fast as its counted bytes. The batch ends when they reach
/// `FULL_DRAW_BYTES`, so what it needs is kept. Only the first three indices are drawn.
#[test]
fn full_batches_make_no_new_draw_buffer() {
    let Some(mut device) = device() else { return };
    let mut red = draw((AT, SIDE), RED, SIDE);
    let length = (DRAW_CHUNK_BYTES / 2) as usize + 4096;
    let indices = [0_u16, 1, 2].into_iter().flat_map(u16::to_le_bytes);
    let indices = indices.chain(std::iter::repeat(0)).take(length).collect();
    red.indices = Some((indices, vk::IndexType::UINT16));
    let mut made = Vec::new();
    for _ in 0..3 {
        let ended = device.batch.ended.len();
        while device.batch.ended.len() == ended {
            device.record(&red).expect("recorded");
        }
        // Both rings: a full batch is sent, and the next one is put in the other.
        let flight = &device.flight;
        let sent = flight.sent.iter().map(|sent| sent.memory.made);
        let spare = flight.spare.iter().map(|(_, memory)| memory.made);
        made.push(device.held.memory.made + sent.chain(spare).sum::<usize>());
    }
    // Each ring makes its buffers in its first batch, and none after.
    assert_eq!(
        made,
        [made[0], 2 * made[0], 2 * made[0]],
        "buffers made by each batch"
    );
    let each = (FULL_DRAW_BYTES / DRAW_CHUNK_BYTES) as usize;
    assert_eq!(device.batch.ended, [each; 3]);
    shows(&mut device, SIDE, (RED, SIDE), RED);
}

/// A refused draw leaves the batch, and the pictures, as they were without it.
#[test]
fn a_refused_draw_records_nothing() {
    let Some(mut device) = device() else { return };
    let red = draw((AT, SIDE), RED, SIDE);
    device.record(&red).expect("drawn");
    let mut own = draw((AT, SIDE), GREEN, SIDE);
    let texture = Texture::from_words([0, 0, 0, 0xfac, 0, 0, 0, 0]);
    own.vertex.bound.push((0, Bound::Target(AT, texture)));
    let error = device.record(&own).expect_err("refused").to_string();
    assert!(error.contains("samples its own target"), "{error}");
    let mut missing = draw((AT, SIDE), GREEN, SIDE);
    let nowhere = Bound::Target(AT + 1, texture);
    missing.vertex.bound.push((0, nowhere));
    assert!(device.record(&missing).is_err());
    assert_eq!(device.batch.draws.len(), 1);
    let green = draw((AT, SIDE), GREEN, 5);
    device.record(&green).expect("drawn");
    shows(&mut device, SIDE, (GREEN, 5), RED);
    assert_eq!(device.batch.ended, [2]);
}

/// Once a submission has failed, everything is refused at once, and nothing waits for it.
/// Draws that were only recorded are released unsubmitted when the device is.
#[test]
fn failures_and_a_shutdown_with_recorded_draws_end() {
    let Some(mut first) = device() else { return };
    let red = draw((AT, SIDE), RED, SIDE);
    first.record(&red).expect("recorded");
    drop(first);

    let mut device = device().expect("a device");
    device.record(&red).expect("recorded");
    device.finish(Flush::Wait).expect("finished");
    device.commands.fail();
    let refused = |result: Result<(), crate::model::Error>| {
        let error = result.expect_err("refused").to_string();
        assert!(error.contains("an earlier submission failed"), "{error}");
    };
    refused(device.record(&red));
    refused(device.draw(&red));
    refused(device.draw_counting(&red).map(drop));
    refused(device.read_target(AT, SIDE, SIDE).map(drop));
    refused(device.finish(Flush::Wait));
    assert_eq!(device.batch.ended, [1]);
}
