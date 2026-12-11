//! The packets whose write the device makes in order with the dispatches before it: an
//! end-of-shader label after compute shaders, and a DMA copy from memory to memory
//! (`memory_queued.rs`, docs/waves/M7.md §27.3).

use super::super::super::renderer::QueuedWrite;
use super::queued_write;
use crate::constants::opcodes::{DMA_DATA, EVENT_WRITE_END_OF_PIPE, EVENT_WRITE_END_OF_SHADER};

/// An end-of-shader body: `event` type, the address, command 2 (the fence's word), `value`.
fn shader_end(event: u32, address: u64, value: u32) -> [u32; 4] {
    let control = 2 << 29 | (address >> 32) as u32;
    [0x600 | event, address as u32, control, value]
}

#[test]
fn a_compute_end_of_shader_fence_is_a_word_the_device_writes() {
    let body = shader_end(0x2f, 0x8_1234_5670, 7);
    let write = queued_write(EVENT_WRITE_END_OF_SHADER, &body);
    let Some(QueuedWrite::Word { address, value }) = write else {
        panic!("not a word: {write:?}");
    };
    assert_eq!((address, value), (0x8_1234_5670, 7));
    let ranges = write.map(|write| write.ranges());
    assert_eq!(ranges, Some(vec![(0x8_1234_5670, 4)]));
}

#[test]
fn a_pixel_end_of_shader_or_an_unaligned_one_is_left_to_the_executor() {
    let pixels = shader_end(0x30, 0x1000, 1);
    assert!(queued_write(EVENT_WRITE_END_OF_SHADER, &pixels).is_none());
    let unaligned = shader_end(0x2f, 0x1002, 1);
    assert!(queued_write(EVENT_WRITE_END_OF_SHADER, &unaligned).is_none());
    assert!(queued_write(EVENT_WRITE_END_OF_PIPE, &[0; 5]).is_none());
}

/// A six-word DMA body with `source` and `target` selects and the count word.
fn dma(source: u32, target: u32, command: u32) -> [u32; 6] {
    [source << 29 | target << 20, 0x100, 8, 0x200, 8, command]
}

#[test]
fn a_dma_from_memory_to_memory_is_a_copy() {
    for (source, target) in [(0, 0), (3, 0), (0, 3), (3, 3)] {
        let write = queued_write(DMA_DATA, &dma(source, target, 64));
        let Some(QueuedWrite::Copy {
            source,
            target,
            bytes,
        }) = write
        else {
            panic!("not a copy: {write:?}");
        };
        assert_eq!((source, target, bytes), (0x8_0000_0100, 0x8_0000_0200, 64));
    }
}

#[test]
fn a_dma_into_or_out_of_the_gds_is_a_transfer_the_device_makes() {
    use super::super::super::renderer::GdsWrite;
    let (source, target) = (0x8_0000_0100, 0x8_0000_0200);
    let cases = [
        // The GDS at the source's low word into memory, through the cache or not.
        (dma(1, 0, 64), (0x100, target, 64, true)),
        (dma(1, 3, 4), (0x100, target, 4, true)),
        // Memory into the GDS at the destination's low word.
        (dma(0, 1, 64), (0x200, source, 64, false)),
        (dma(3, 1, 512), (0x200, source, 512, false)),
    ];
    for (body, (offset, address, bytes, out)) in cases {
        let write = queued_write(DMA_DATA, &body).expect("a transfer");
        let (wanted, ranges) = match out {
            true => (
                GdsWrite::Out {
                    offset,
                    target: address,
                    bytes,
                },
                vec![(address, bytes)],
            ),
            false => (
                GdsWrite::In {
                    source: address,
                    offset,
                    bytes,
                },
                vec![(address, bytes)],
            ),
        };
        assert_eq!(
            format!("{write:?}"),
            format!("{:?}", QueuedWrite::Gds(wanted))
        );
        assert_eq!((write.ranges(), write.writes_guest()), (ranges, out));
    }
    // The packet's word fills the GDS: no guest memory is read or written.
    let fill = queued_write(DMA_DATA, &dma(2, 1, 512)).expect("a fill");
    let (offset, word, bytes) = (0x200, 0x100, 512);
    let wanted = QueuedWrite::Gds(GdsWrite::Fill {
        offset,
        word,
        bytes,
    });
    assert_eq!(format!("{fill:?}"), format!("{wanted:?}"));
    assert_eq!((fill.ranges(), fill.writes_guest()), (Vec::new(), false));
}

#[test]
fn a_gds_range_past_its_end_or_between_two_gds_ranges_is_left_to_the_executor() {
    // 0x200 + 0xfe00 is the GDS's last byte; one dword more leaves it.
    assert!(queued_write(DMA_DATA, &dma(2, 1, 0xfe00)).is_some());
    assert!(queued_write(DMA_DATA, &dma(2, 1, 0xfe04)).is_none());
    assert!(queued_write(DMA_DATA, &dma(1, 0, 0xff04)).is_none());
    assert!(queued_write(DMA_DATA, &dma(1, 1, 64)).is_none());
    assert!(queued_write(DMA_DATA, &dma(1, 0, 64 | 1 << 27)).is_none());
}

#[test]
fn a_dma_of_a_word_to_memory_a_register_or_no_bytes_is_left_to_the_executor() {
    for body in [
        dma(2, 0, 64),
        dma(0, 0, 64 | 1 << 26),
        dma(0, 0, 64 | 1 << 27),
        dma(0, 0, 64 | 1 << 29),
        dma(0, 0, 0),
    ] {
        assert!(queued_write(DMA_DATA, &body).is_none(), "{body:x?}");
    }
}
