//! The records a draw's streams copy, against a model that reads every vertex's attribute the
//! way the device does from a whole copy and from the shorter one.

use ash::vk;

use super::{Copied, Fetch, Reach, element};
use crate::model::descriptors::BufferView;

/// A V# of `records` records of `stride` bytes, of data format `format`.
fn view(stride: u32, records: u32, format: u32) -> BufferView {
    let (address, data_format, number_format) = (0x1000, format, 7);
    BufferView {
        address,
        stride,
        records,
        data_format,
        number_format,
    }
}

fn indices16(values: &[u16]) -> (Vec<u8>, vk::IndexType) {
    let bytes = values.iter().flat_map(|value| value.to_le_bytes());
    (bytes.collect(), vk::IndexType::UINT16)
}

fn indices32(values: &[u32]) -> (Vec<u8>, vk::IndexType) {
    let bytes = values.iter().flat_map(|value| value.to_le_bytes());
    (bytes.collect(), vk::IndexType::UINT32)
}

fn vertex(view: &BufferView, offset: u32) -> Fetch<'_> {
    Fetch::new(view, offset, false)
}

fn copied(start: u64, length: u64, outside: bool) -> Copied {
    Copied {
        start,
        length,
        outside,
    }
}

/// What the device reads for `record` from a binding of `length` bytes that starts at `start`
/// bytes into the V#: Vulkan's rule (in range when the attribute ends within the size rounded
/// down to whole strides), and `None` when out of range (0 on a robust device).
fn device(view: &BufferView, (start, length): (u64, u64), record: i64, offset: u32) -> Option<u64> {
    let stride = i64::from(view.stride);
    let at = record * stride - start.cast_signed() + i64::from(offset);
    let end = at + element(view.data_format).0.cast_signed();
    let bound = length.cast_signed() - length.cast_signed() % stride.max(1);
    (at >= 0 && end <= bound).then(|| (at + start.cast_signed()).cast_unsigned())
}

/// Every vertex's record, for both copies, reads the same guest byte or nothing.
fn same_reads(view: &BufferView, indices: &[i64], offset: u32, reach: &Reach) {
    let copied = reach.copied(vertex(view, offset));
    for record in indices {
        let whole = device(view, (0, view.bytes()), *record, offset);
        let part = device(view, (copied.start, copied.length), *record, offset);
        assert_eq!(
            whole, part,
            "record {record} of {view:?}, copied {copied:?}"
        );
    }
    assert!(copied.start + copied.length <= view.bytes(), "{copied:?}");
    if copied.length > 0 {
        assert_eq!(copied.start, reach.first_vertex() * u64::from(view.stride));
    }
}

#[test]
fn an_indexed_draw_copies_from_its_least_to_its_greatest_index() {
    let view = view(16, 100, 14);
    let reach = Reach::new(Some(&indices16(&[40, 12, 30])), 3, 0, 1);
    assert_eq!(
        reach.copied(vertex(&view, 0)),
        copied(12 * 16, 29 * 16, false)
    );
    same_reads(&view, &[12, 30, 40], 0, &reach);
}

#[test]
fn a_draw_without_indices_copies_its_count_from_the_vertex_offset() {
    let view = view(32, 100, 11);
    let reach = Reach::new(None, 10, 5, 1);
    assert_eq!(
        reach.copied(vertex(&view, 8)),
        copied(5 * 32, 10 * 32, false)
    );
    same_reads(&view, &(5..15).collect::<Vec<_>>(), 8, &reach);
}

#[test]
fn the_vertex_offset_is_added_to_each_index_and_lowered_by_the_first_record() {
    let view = view(12, 1000, 13);
    let reach = Reach::new(Some(&indices32(&[7, 3, 9])), 3, 100, 1);
    assert_eq!(reach.first_vertex(), 103);
    assert_eq!(reach.lowered(100).ok(), Some(-3));
    same_reads(&view, &[107, 103, 109], 0, &reach);
    // A lowered offset that 32 bits can't hold is refused by name.
    let far = Reach::new(Some(&indices32(&[0xf000_0000])), 1, 0, 1);
    let error = far.lowered(0).err().map(|error| error.to_string());
    assert!(error.is_some_and(|it| it.contains("4026531840")));
}

#[test]
fn indices_past_the_records_are_clamped_and_still_read_nothing() {
    let view = view(16, 10, 14);
    let reach = Reach::new(Some(&indices16(&[2, 9, 10, 0xffff])), 4, 0, 1);
    assert_eq!(reach.copied(vertex(&view, 0)), copied(32, 8 * 16, true));
    same_reads(&view, &[2, 9, 10, 0xffff], 0, &reach);
    // Every index past the records: nothing is copied.
    let reach = Reach::new(Some(&indices16(&[12, 20])), 2, 0, 1);
    assert_eq!(reach.copied(vertex(&view, 0)), copied(0, 0, true));
    same_reads(&view, &[12, 20], 0, &reach);
}

/// The refusal's text; empty when the stream is not refused.
fn refusal(reach: &Reach, view: &BufferView, robust: bool) -> String {
    let error = reach.checked(vertex(view, 0), robust).err();
    error.map(|it| it.to_string()).unwrap_or_default()
}

/// Without robust buffers: padded to the last record fetched (2..=10), or refused before it.
#[test]
fn a_fetch_past_the_records_is_padded_or_refused_by_name_without_robust_buffers() {
    let view = view(16, 10, 14);
    let reach = Reach::new(Some(&indices16(&[2, 10])), 2, 0, 1);
    for robust in [true, false] {
        let ok = reach.checked(vertex(&view, 0), robust).ok();
        assert_eq!(ok, Some(copied(32, 128, true)));
    }
    assert_eq!(reach.padded(vertex(&view, 0)), Some(9 * 16));
    let before = Reach::new(Some(&indices16(&[2, 10])), 2, -5, 1);
    let error = refusal(&before, &view, false);
    for part in ["past the 10 records", "0x1000", "robustBufferAccess2"] {
        assert!(error.contains(part), "{part}: {error}");
    }
}

/// Fewer than four float channels: past the records the device would read w as 1, the console
/// 0, so only a draw whose indices reach past them is refused.
#[test]
fn a_fetch_past_the_records_of_fewer_than_four_channels_is_refused_by_name() {
    let past = Reach::new(Some(&indices16(&[2, 10])), 2, 0, 1);
    let inside = Reach::new(Some(&indices16(&[2, 9])), 2, 0, 1);
    for (format, channels) in [(4, 1), (5, 2), (11, 2), (13, 3)] {
        let view = view(16, 10, format);
        let error = refusal(&past, &view, true);
        let channels = format!("of {channels} channels");
        for part in ["past the 10 records", &channels, "w as 1"] {
            assert!(error.contains(part), "{part}: {error}");
        }
        assert!(inside.checked(vertex(&view, 0), true).is_ok(), "{format}");
    }
    // Four channels, or an integer stream (given as four words), reads 0 everywhere.
    let mut integers = view(16, 10, 13);
    integers.number_format = 4;
    for view in [
        view(16, 10, 14),
        view(16, 10, 10),
        view(16, 10, 12),
        integers,
    ] {
        assert!(past.checked(vertex(&view, 0), true).is_ok(), "{view:?}");
    }
}

#[test]
fn a_negative_vertex_offset_reads_nothing_below_the_first_record() {
    let view = view(16, 10, 14);
    let reach = Reach::new(Some(&indices16(&[1, 4])), 2, -3, 1);
    assert_eq!(reach.copied(vertex(&view, 0)), copied(0, 32, true));
    same_reads(&view, &[-2, 1], 0, &reach);
}

#[test]
fn an_attribute_wider_than_the_rest_of_its_record_keeps_the_next_record() {
    // 16 bytes at offset 8 of a 16-byte stride: the last used record reads into the next one.
    let view = view(16, 10, 14);
    let reach = Reach::new(Some(&indices16(&[3, 5])), 2, 0, 1);
    assert_eq!(reach.copied(vertex(&view, 8)), copied(48, 4 * 16, false));
    same_reads(&view, &[3, 5], 8, &reach);
    // At the V#'s last record, nothing past it is copied, and the device reads 0 as before.
    let reach = Reach::new(Some(&indices16(&[9])), 1, 0, 1);
    assert_eq!(reach.copied(vertex(&view, 8)).length, 16);
    same_reads(&view, &[9], 8, &reach);
}

#[test]
fn instance_streams_copy_one_record_for_each_instance() {
    let view = view(16, 10, 14);
    let fetch = Fetch::new(&view, 0, true);
    let reach = Reach::new(Some(&indices16(&[50, 60])), 2, 7, 4);
    assert_eq!(reach.copied(fetch), copied(0, 64, false));
    let reach = Reach::new(None, 3, 0, 12);
    assert_eq!(reach.copied(fetch), copied(0, 160, true));
    let reach = Reach::new(None, 3, 0, 0);
    assert_eq!(reach.copied(fetch), copied(0, 0, false));
}

#[test]
fn a_stride_of_zero_copies_the_records_as_bytes() {
    let view = view(0, 16, 14);
    let reach = Reach::new(Some(&indices16(&[400, 500])), 2, 0, 1);
    assert_eq!(reach.copied(vertex(&view, 0)), copied(0, 16, false));
    let past = reach.copied(vertex(&view, 4));
    assert!(past.outside, "16 bytes read from 4 of 16");
}

#[test]
fn a_draw_of_no_vertices_copies_nothing() {
    let view = view(16, 10, 14);
    let none = Reach::new(None, 0, 0, 1);
    assert_eq!(none.copied(vertex(&view, 0)), copied(0, 0, false));
    let empty = Reach::new(Some(&indices16(&[])), 0, 0, 1);
    assert_eq!(empty.copied(vertex(&view, 0)).length, 0);
}

/// Random draws: every record that a whole copy reads, the shorter copy reads at the same byte.
#[test]
fn random_draws_read_the_same_bytes_as_a_whole_copy() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = |limit: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % limit
    };
    for _ in 0..2000 {
        let format = [4, 10, 11, 12, 13, 14][next(6) as usize];
        let stride = [4, 8, 12, 16, 20, 32, 48][next(7) as usize];
        let records = next(64) as u32;
        let view = view(stride, records, format);
        let count = next(12) as usize;
        let values: Vec<u32> = (0..count).map(|_| next(80) as u32).collect();
        let offset = next(40) as i32 - 20;
        let indices = match next(2) == 0 {
            true => indices32(&values),
            false => indices16(&values.iter().map(|it| *it as u16).collect::<Vec<_>>()),
        };
        let reach = Reach::new(Some(&indices), count as u32, offset, 1);
        let attribute = next(u64::from(stride)) as u32;
        let read = values.iter().map(|it| i64::from(*it) + i64::from(offset));
        let read: Vec<i64> = read.collect();
        same_reads(&view, &read, attribute, &reach);
        let outside = read.iter().any(|it| *it < 0 || *it >= i64::from(records));
        assert_eq!(reach.copied(vertex(&view, attribute)).outside, outside);
    }
}
