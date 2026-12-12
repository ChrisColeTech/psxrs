//! A picture's order count, the key a decoder outputs its pictures by (H.264 §8.2.1): for each
//! of the three POC types, the frame's top-field count from the slice header and the state the
//! earlier pictures left. A memory-management operation 5 is not read (x264, which made the
//! titles' movies, never writes one); an IDR picture starts the count again.

use super::h264::{Slice, Sps};

#[derive(Debug, Default)]
pub(crate) struct Counter {
    prev_msb: i64,
    prev_lsb: i64,
    prev_frame_num: u32,
    prev_frame_num_offset: i64,
}

impl Counter {
    /// The picture's order count; the state moves on to it.
    pub(crate) fn next(&mut self, sps: &Sps, slice: &Slice) -> i64 {
        let offset = self.frame_num_offset(sps, slice);
        let poc = match sps.poc_type {
            0 => self.type0(sps, slice),
            1 => type1(sps, slice, offset),
            _ => type2(slice, offset),
        };
        self.prev_frame_num = slice.frame_num;
        self.prev_frame_num_offset = offset;
        poc
    }

    /// `FrameNumOffset` (§8.2.1.2, §8.2.1.3): it grows by `MaxFrameNum` when `frame_num` wraps.
    fn frame_num_offset(&self, sps: &Sps, slice: &Slice) -> i64 {
        if slice.idr {
            0
        } else if self.prev_frame_num > slice.frame_num {
            self.prev_frame_num_offset + (1i64 << sps.log2_max_frame_num)
        } else {
            self.prev_frame_num_offset
        }
    }

    /// §8.2.1.1: the most significant part follows the lsb's wraps since the last reference.
    fn type0(&mut self, sps: &Sps, slice: &Slice) -> i64 {
        if slice.idr {
            (self.prev_msb, self.prev_lsb) = (0, 0);
        }
        let max = 1i64 << sps.log2_max_poc_lsb;
        let lsb = i64::from(slice.poc_lsb);
        let msb = if lsb < self.prev_lsb && self.prev_lsb - lsb >= max / 2 {
            self.prev_msb + max
        } else if lsb > self.prev_lsb && lsb - self.prev_lsb > max / 2 {
            self.prev_msb - max
        } else {
            self.prev_msb
        };
        if slice.reference {
            (self.prev_msb, self.prev_lsb) = (msb, lsb);
        }
        msb + lsb
    }
}

/// §8.2.1.2: the expected count from the SPS's cycle of reference offsets, plus the slice's delta.
fn type1(sps: &Sps, slice: &Slice, offset: i64) -> i64 {
    let cycle = &sps.offsets_for_ref;
    let mut absolute = if cycle.is_empty() {
        0
    } else {
        offset + i64::from(slice.frame_num)
    };
    if !slice.reference && absolute > 0 {
        absolute -= 1;
    }
    let mut expected = 0i64;
    if absolute > 0 {
        let length = cycle.len() as i64;
        let per_cycle: i64 = cycle.iter().map(|&delta| i64::from(delta)).sum();
        let (count, inside) = ((absolute - 1) / length, (absolute - 1) % length);
        expected = count * per_cycle;
        expected += cycle[..=inside as usize]
            .iter()
            .map(|&delta| i64::from(delta))
            .sum::<i64>();
    }
    if !slice.reference {
        expected += i64::from(sps.offset_for_non_ref);
    }
    expected + i64::from(slice.delta_poc)
}

/// §8.2.1.3: output order is decode order, counted from `frame_num`.
fn type2(slice: &Slice, offset: i64) -> i64 {
    if slice.idr {
        return 0;
    }
    let doubled = 2 * (offset + i64::from(slice.frame_num));
    if slice.reference {
        doubled
    } else {
        doubled - 1
    }
}
