//! The guest bytes a packet's own write covers (`written.rs`), which are all the texture reads
//! the renderer lets go of after it.

use super::written;
use crate::constants::opcodes::{DMA_DATA, DRAW_INDEX_2, RELEASE_MEMORY, WRITE_DATA};

#[test]
fn a_data_write_covers_its_words() {
    let body = [5 << 8, 0x1000, 0x2, 7, 8, 9];
    assert_eq!(written(WRITE_DATA, &body), Some((0x2_0000_1000, 12)));
}

#[test]
fn a_dma_into_memory_covers_its_count_and_one_into_the_gds_none() {
    let into_memory = [0, 0, 0, 0x4000, 0, 256];
    assert_eq!(written(DMA_DATA, &into_memory), Some((0x4000, 256)));
    let into_gds = [1 << 20, 0, 0, 0x10, 0, 64];
    assert_eq!(written(DMA_DATA, &into_gds), Some((0x10, 0)));
    let into_registers = [0, 0, 0, 0x3022c, 0, 1 << 27 | 4];
    assert_eq!(written(DMA_DATA, &into_registers), Some((0x3022c, 0)));
}

#[test]
fn a_release_covers_its_data_select() {
    let release = |select: u32, data: u32| [0, select << 29, 0x800, 0, data, 0];
    assert_eq!(written(RELEASE_MEMORY, &release(0, 0)), Some((0x800, 0)));
    assert_eq!(written(RELEASE_MEMORY, &release(1, 0)), Some((0x800, 4)));
    assert_eq!(written(RELEASE_MEMORY, &release(2, 0)), Some((0x800, 8)));
    assert_eq!(
        written(RELEASE_MEMORY, &release(5, 3 << 16)),
        Some((0x800, 12))
    );
    assert_eq!(written(RELEASE_MEMORY, &release(6, 0)), None);
}

#[test]
fn a_short_packet_or_another_one_is_not_placed() {
    assert_eq!(written(WRITE_DATA, &[0, 0]), None);
    assert_eq!(written(DRAW_INDEX_2, &[0, 0, 0]), None);
}
