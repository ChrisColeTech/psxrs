use ash::vk;
use os::watch::Stamp;

use super::{Asked, FirstPassState, LooksState};
use crate::services::renderer::pool::Pool;

fn stamp(epoch: u64) -> Stamp {
    Stamp { epoch, layout: 1 }
}

fn noted(pool: &mut Pool, looks: &LooksState, asked: &[Asked]) {
    let published = looks.published.lock();
    published.expect("lock").note(pool, asked);
}

#[test]
fn the_looks_stage_sees_the_stamps_the_binding_stage_left() {
    let (mut pool, mut looks) = (Pool::default(), LooksState::default());
    let (stream, buffer) = ((0x1000, 16), (0x2000, 8));
    assert_eq!(looks.stream_since(stream), None, "nothing published yet");
    pool.streams.keep(stream, &[1; 16], false, stamp(4));
    pool.buffers.keep(buffer, &[2; 8], false, stamp(5));
    noted(
        &mut pool,
        &looks,
        &[Asked::Stream(stream), Asked::Buffer(buffer)],
    );
    assert_eq!(looks.stream_since(stream), Some(stamp(4)));
    assert_eq!(looks.buffer_since(buffer), Some(stamp(5)));
    assert_eq!(looks.buffer_since(stream), None, "kinds are kept apart");
    pool.streams.keep(stream, &[3; 16], false, stamp(9));
    noted(&mut pool, &looks, &[Asked::Stream(stream)]);
    assert_eq!(
        looks.stream_since(stream),
        Some(stamp(9)),
        "a newer stamp replaces it"
    );
    let made = looks.handed();
    let asked = [
        Asked::Stream(stream),
        Asked::Stream(stream),
        Asked::Buffer(buffer),
        Asked::Buffer(stream),
        Asked::Stream(stream),
    ];
    assert_eq!(
        made.asked, asked,
        "what the first pass asked goes with it, in order"
    );
    assert!(looks.handed().asked.is_empty(), "and nothing of it stays");
    noted(&mut pool, &looks, &[Asked::Stream((0x9000, 4))]);
    assert_eq!(
        looks.stream_since((0x9000, 4)),
        None,
        "a range not kept has no stamp"
    );
}

#[test]
fn index_ends_are_taken_only_for_the_stamp_and_kind_they_were_found_with() {
    let (mut pool, mut looks) = (Pool::default(), LooksState::default());
    let at = (0x3000, 6);
    let indices: Vec<u8> = [3u16, 9, 5]
        .iter()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    pool.streams.keep(at, &indices, false, stamp(2));
    let u16s = vk::IndexType::UINT16;
    noted(&mut pool, &looks, &[Asked::Index(at, u16s)]);
    assert_eq!(looks.index_ends(at, u16s), Some(Some((3, 9))));
    assert_eq!(
        looks.index_ends(at, vk::IndexType::UINT32),
        None,
        "another kind"
    );
    pool.streams.keep(at, &indices, true, stamp(7));
    noted(&mut pool, &looks, &[Asked::Stream(at)]);
    assert_eq!(
        looks.index_ends(at, u16s),
        None,
        "found with an older stamp"
    );
}
