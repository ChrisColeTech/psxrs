//! The GDS ranges a DMA packet reads and writes, and a release copies: the guest's own
//! initializations of the one device GDS (`transfers.rs`, `memory.rs`, docs/waves/M7.md §22).

use super::super::memory::release_gds_range;
use super::gds_ranges;

/// A six-word DMA body with `source` and `target` selects and `count` bytes.
fn dma(source: u32, source_low: u32, target: u32, target_low: u32, command: u32) -> [u32; 6] {
    let control = source << 29 | target << 20;
    [control, source_low, 0, target_low, 0, command]
}

#[test]
fn a_dma_from_memory_into_the_gds_writes_its_range() {
    let body = dma(0, 0, 1, 0x10, 64);
    let (source, target) = gds_ranges(&body).expect("a valid transfer");
    assert_eq!(source, None);
    assert_eq!(target, Some(0x10..0x50));
}

#[test]
fn a_dma_out_of_the_gds_reads_its_range() {
    let body = dma(1, 0x100, 0, 0, 32);
    let (source, target) = gds_ranges(&body).expect("a valid transfer");
    assert_eq!(source, Some(0x100..0x120));
    assert_eq!(target, None);
}

#[test]
fn a_dma_between_gds_words_reads_and_writes() {
    let body = dma(1, 0, 1, 0x40, 16);
    let (source, target) = gds_ranges(&body).expect("a valid transfer");
    assert_eq!(source, Some(0..16));
    assert_eq!(target, Some(0x40..0x50));
}

#[test]
fn a_dma_to_a_register_names_no_gds_target() {
    // Bit 27: the destination is a register byte offset, not the GDS.
    let body = dma(0, 0, 1, 0, 8 | 1 << 27);
    let (source, target) = gds_ranges(&body).expect("a valid transfer");
    assert_eq!((source, target), (None, None));
}

#[test]
fn a_dma_past_the_gds_is_named() {
    let body = dma(0, 0, 1, 0xffff, 16);
    let error = gds_ranges(&body).expect_err("past the 64 KiB");
    assert!(error.contains("leaves it"), "{error}");
}

#[test]
fn a_release_reads_the_gds_for_select_five_only() {
    // data_low's upper 16 bits are the dword count; the low 16 the byte offset.
    let body = [0, 5 << 29, 0x8000_0000, 0, (4 << 16) | 0x20, 0];
    assert_eq!(release_gds_range(&body).expect("a range"), Some(0x20..0x30));
    let other = [0, 2 << 29, 0, 0, 0, 0];
    assert_eq!(release_gds_range(&other).expect("no range"), None);
}
