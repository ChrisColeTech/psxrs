#![allow(clippy::expect_used)]

//! The z of a draw's vertices, from made-up loads, with no device. The line of a whole draw is
//! in `range`.

use std::collections::BTreeSet;

use ash::vk;
use shader::{BufferShape, FetchedBuffer, IndexSource, Input};

use super::{depths, vertices};

/// A load of three floats from records of 24 bytes, whose index has `base` added.
fn load(base: u32) -> FetchedBuffer {
    let descriptor = [0x1000, 24 << 16, 100, 0x4a3ac];
    FetchedBuffer {
        shape: BufferShape::of(descriptor).expect("a buffer"),
        descriptor,
        offset: 0,
        scalar_offset: 0,
        index: Some(IndexSource {
            input: Input::VertexId,
            base,
        }),
    }
}

/// Records of 24 bytes with these z, and other values around them.
fn records(depths: &[f32]) -> Vec<u8> {
    let record = |z: &f32| [9.0, -9.0, *z, 8.0, -8.0, 7.0];
    let values = depths.iter().flat_map(record);
    values.flat_map(f32::to_le_bytes).collect()
}

#[test]
fn indices_of_both_sizes_give_each_vertex_once_with_the_offset() {
    let short: Vec<u8> = [4u16, 5, 6, 5, 7, 6]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let long: Vec<u8> = [70_000u32, 3, 3]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let found = vertices(Some(&(short, vk::IndexType::UINT16)), 6, 2);
    assert_eq!(found, BTreeSet::from([6, 7, 8, 9]));
    let found = vertices(Some(&(long, vk::IndexType::UINT32)), 3, -1);
    assert_eq!(found, BTreeSet::from([2, 69_999]));
    let none: Option<&(Vec<u8>, vk::IndexType)> = None;
    assert_eq!(vertices(none, 3, 5), BTreeSet::from([5, 6, 7]));
}

/// All of the draw's vertices are read, however far into the buffer, and no others.
#[test]
fn every_vertex_of_the_draw_is_read_and_no_other() {
    let mut all = vec![5.0; 50];
    (all[40], all[41], all[43]) = (-0.5, 0.25, 0.75);
    let bytes = records(&all);
    let found = depths(&load(0), &bytes, &BTreeSet::from([40, 41, 43]));
    let wanted = "3 vertices, z from -0.5 to 0.75, 0 NaN, 0 not bound";
    assert_eq!(found, wanted);
    let found = depths(&load(40), &bytes, &BTreeSet::from([0, 1, 3]));
    assert_eq!(found, wanted, "with a base");
    let mut later = load(39);
    (later.offset, later.scalar_offset) = (16, 8);
    let found = depths(&later, &bytes, &BTreeSet::from([0, 1, 3]));
    assert_eq!(found, wanted, "with both offsets");
}

/// What can't be read is counted or named, and never left out.
#[test]
fn what_is_not_known_is_said() {
    let bytes = records(&[0.5, f32::NAN]);
    let used = BTreeSet::from([0, 1, 2]);
    let found = depths(&load(0), &bytes, &used);
    assert!(found.ends_with("z from 0.5 to 0.5, 1 NaN, 1 not bound"));
    let mut other = load(0);
    other.index = None;
    assert!(depths(&other, &bytes, &used).contains("isn't known: its index"));
    let mut other = load(0);
    // Its third value is the second one in memory.
    other.descriptor[3] = other.descriptor[3] & !(7 << 6) | 5 << 6;
    assert!(depths(&other, &bytes, &used).contains("channel select 5"));
}
