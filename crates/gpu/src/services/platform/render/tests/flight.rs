#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): batches sent and left in flight while the next is recorded, on
//! physical device 1. Run these with the validation layer too: it reports a command buffer
//! recorded again, or anything destroyed, while the device still uses it.

use ash::vk;

use super::RenderDevice;
use super::requests::{AT, RED, SIDE, device, draw};
use crate::constants::BATCH_DRAWS;
use crate::model::descriptors::Texture;
use crate::services::flushes::Flush;
use crate::services::renderer::request::{Bound, DrawRequest};

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
/// A second target, which the draws at `AT` sample.
const OTHER: u64 = 0x2_0000;

/// The command buffers of the batches in flight, oldest first.
fn in_flight(device: &RenderDevice) -> Vec<vk::CommandBuffer> {
    device
        .flight
        .sent
        .iter()
        .map(|sent| sent.commands.buffer)
        .collect()
}

/// A sent batch stays in flight with its draws while the next batch is recorded into the
/// other command buffer. Sending that one first waits for the first and takes it back.
#[test]
fn a_sent_batch_runs_while_the_next_is_recorded() {
    let Some(mut device) = device() else { return };
    let whole = draw((AT, SIDE), RED, SIDE);
    device.record(&whole).expect("recorded");
    device.record(&whole).expect("recorded");
    let first = device.commands.buffer;
    device.send(Flush::EndOfPipe).expect("sent");
    assert_eq!(in_flight(&device), [first]);
    assert_eq!(device.flight.sent[0].draws.len(), 2, "held until its fence");
    assert!(device.batch.timed.is_empty(), "not waited for");
    assert!(device.flight.spare.is_none());
    device.record(&whole).expect("recorded");
    let second = device.commands.buffer;
    assert_ne!(second, first, "the other command buffer");
    device.send(Flush::EndOfPipe).expect("sent");
    assert_eq!(in_flight(&device), [second]);
    assert_eq!(device.batch.timed.len(), 1, "the first was waited for");
    assert_eq!(device.commands.buffer, first, "used again after its fence");
    device.finish(Flush::Wait).expect("finished");
    assert!(in_flight(&device).is_empty());
    assert_eq!(
        (device.batch.ended.clone(), device.batch.timed.len()),
        (vec![2, 1], 2)
    );
}

/// A full batch is sent, not waited for. Every flush that waits waits for every batch in
/// flight, and sending nothing leaves nothing in flight.
#[test]
fn waiting_flushes_wait_for_every_batch_in_flight() {
    let Some(mut device) = device() else { return };
    let whole = draw((AT, SIDE), RED, SIDE);
    for _ in 0..BATCH_DRAWS {
        device.record(&whole).expect("recorded");
    }
    assert_eq!(
        (device.batch.ended.clone(), in_flight(&device).len()),
        (vec![BATCH_DRAWS], 1)
    );
    device.finish(Flush::Wait).expect("finished");
    let waiting = [
        Flush::Wait,
        Flush::EndOfShader,
        Flush::BufferEnd,
        Flush::TargetShown,
        Flush::TargetReplaced,
        Flush::Alone,
    ];
    for why in waiting {
        device.record(&whole).expect("recorded");
        device.send(Flush::EndOfPipe).expect("sent");
        device.record(&whole).expect("recorded");
        device.finish(why).expect("finished");
        assert!(in_flight(&device).is_empty(), "{why:?}");
        assert!(device.flight.spare.is_some(), "{why:?}");
    }
    device.send(Flush::EndOfPipe).expect("nothing to send");
    assert!(in_flight(&device).is_empty());
    assert_eq!(device.batch.timed.len(), 1 + 2 * waiting.len());
}

/// A draw at `AT` that samples a 1-texel part of the target at `OTHER`, which takes a part
/// image.
fn sampling_a_part() -> DrawRequest {
    let texture = Texture::from_words([0, 0, 0, 0xfac, 0, 0, 0, 0]);
    let mut request = draw((AT, SIDE), GREEN, SIDE);
    request
        .vertex
        .bound
        .push((0, Bound::Target(OTHER, texture)));
    request
}

/// What a batch in flight uses isn't used again before its fence: its part images stay with
/// its draws, and its draws' places stay in its ring, while the next draws use the other.
#[test]
fn nothing_is_used_again_before_its_fence() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((OTHER, SIDE), RED, SIDE))
        .expect("recorded");
    device.record(&sampling_a_part()).expect("recorded");
    device.send(Flush::EndOfPipe).expect("sent");
    let held: usize = device.flight.sent[0]
        .draws
        .iter()
        .map(|it| it.parts.len())
        .sum();
    assert_eq!(
        (held, device.held.parts.free_count()),
        (1, 0),
        "held by its draw"
    );
    device.record(&sampling_a_part()).expect("recorded");
    assert_eq!(
        device.held.parts.free_count(),
        0,
        "a new image, not the one in flight"
    );
    let rings = (&device.held.memory, &device.flight.sent[0].memory);
    assert!(!std::ptr::eq(rings.0, rings.1));
    device.finish(Flush::Wait).expect("finished");
    assert_eq!(
        device.held.parts.free_count(),
        2,
        "both back after their fences"
    );
}

/// Draws in a batch recorded while an earlier one runs land after it: the target shows the
/// later draw where both drew.
#[test]
fn a_later_batch_draws_after_the_one_in_flight() {
    let Some(mut device) = device() else { return };
    device
        .record(&draw((AT, SIDE), RED, SIDE))
        .expect("recorded");
    device.send(Flush::EndOfPipe).expect("sent");
    device
        .record(&draw((AT, SIDE), GREEN, 10))
        .expect("recorded");
    device.send(Flush::EndOfPipe).expect("sent");
    let found = device.read_target(AT, SIDE, SIDE).expect("read");
    let found = found.expect("a drawn target");
    for (index, texel) in (0..).zip(found.as_chunks::<4>().0) {
        let wanted = if index % SIDE < 10 { GREEN } else { RED };
        assert_eq!(*texel, wanted.map(|value| value as u8 * 255), "{index}");
    }
}
