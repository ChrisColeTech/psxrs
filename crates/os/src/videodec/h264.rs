//! The H.264 header fields that give a picture's display order: from the SPS the frame-number
//! and POC parameters and the reorder depth, from the PPS its SPS, and from a slice header the
//! frame number and POC fields (H.264 §7.3.2.1, §7.3.2.2, §7.3.3, §E.1.1, Table A-1).

use super::bits::Bits;
use super::vui::{self, MAX_DPB_FRAMES};

/// How many header bytes are read: the fields wanted are all near the front.
const HEADER_BYTES: usize = 64;
/// An SPS may carry scaling lists before the fields wanted.
const SPS_BYTES: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sps {
    pub(crate) log2_max_frame_num: u32,
    pub(crate) poc_type: u32,
    pub(crate) log2_max_poc_lsb: u32,
    pub(crate) delta_always_zero: bool,
    pub(crate) offset_for_non_ref: i32,
    pub(crate) offsets_for_ref: Vec<i32>,
    pub(crate) frame_mbs_only: bool,
    pub(crate) separate_colour_plane: bool,
    /// Pictures that may wait for a later-decoded one: the VUI's `max_num_reorder_frames`,
    /// else none for POC type 2 (output order is decode order), else the level's DPB size.
    pub(crate) reorder: u32,
}

/// The slice-header fields the POC needs, for the picture's first slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Slice {
    pub(crate) idr: bool,
    pub(crate) reference: bool,
    pub(crate) pps: u32,
    pub(crate) frame_num: u32,
    pub(crate) poc_lsb: u32,
    pub(crate) delta_poc: i32,
}

/// `seq_parameter_set_rbsp` up to the VUI's bitstream restriction: `(id, sps)`.
pub(crate) fn sps(payload: &[u8]) -> Option<(u32, Sps)> {
    let mut bits = Bits::new(payload, SPS_BYTES);
    let profile = bits.u(8)?;
    bits.u(8)?;
    let level = bits.u(8)?;
    let id = bits.ue()?;
    let mut sps = Sps::default();
    if matches!(
        profile,
        100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134
    ) {
        let chroma = bits.ue()?;
        if chroma == 3 {
            sps.separate_colour_plane = bits.flag()?;
        }
        bits.ue()?;
        bits.ue()?;
        bits.u(1)?;
        if bits.flag()? {
            for list in 0..if chroma == 3 { 12 } else { 8 } {
                if bits.flag()? {
                    skip_scaling_list(&mut bits, if list < 6 { 16 } else { 64 })?;
                }
            }
        }
    }
    sps.log2_max_frame_num = bits.ue()? + 4;
    sps.poc_type = bits.ue()?;
    if sps.poc_type == 0 {
        sps.log2_max_poc_lsb = bits.ue()? + 4;
    } else if sps.poc_type == 1 {
        sps.delta_always_zero = bits.flag()?;
        sps.offset_for_non_ref = bits.se()?;
        bits.se()?;
        let cycle = bits.ue()?.min(255);
        sps.offsets_for_ref = (0..cycle).map(|_| bits.se()).collect::<Option<_>>()?;
    }
    bits.ue()?;
    bits.u(1)?;
    let width_mbs = bits.ue()? + 1;
    let height_units = bits.ue()? + 1;
    sps.frame_mbs_only = bits.flag()?;
    let height_mbs = height_units * if sps.frame_mbs_only { 1 } else { 2 };
    sps.reorder = match sps.poc_type {
        2 => 0,
        _ => vui::level_dpb_frames(level, width_mbs * height_mbs),
    };
    if let Some(reorder) = vui::reorder(&mut bits, sps.frame_mbs_only) {
        sps.reorder = reorder.min(MAX_DPB_FRAMES);
    }
    Some((id, sps))
}

fn skip_scaling_list(bits: &mut Bits, size: u32) -> Option<()> {
    let (mut last, mut next) = (8i32, 8i32);
    for _ in 0..size {
        if next != 0 {
            next = (last + bits.se()? + 256) % 256;
        }
        last = if next == 0 { last } else { next };
    }
    Some(())
}

/// `pic_parameter_set_rbsp`'s ids: `(pps id, sps id)`.
pub(crate) fn pps(payload: &[u8]) -> Option<(u32, u32)> {
    let mut bits = Bits::new(payload, HEADER_BYTES);
    Some((bits.ue()?, bits.ue()?))
}

/// The first slice's PPS id, before the SPS it names is known.
pub(crate) fn slice_pps(payload: &[u8]) -> Option<u32> {
    let mut bits = Bits::new(payload, HEADER_BYTES);
    bits.ue()?;
    bits.ue()?;
    bits.ue()
}

/// `slice_header` up to the POC fields; `header` is the NAL header byte.
pub(crate) fn slice(header: u8, payload: &[u8], sps: &Sps) -> Option<Slice> {
    let mut bits = Bits::new(payload, HEADER_BYTES);
    let mut slice = Slice {
        idr: header & 0x1f == 5,
        reference: header & 0x60 != 0,
        ..Slice::default()
    };
    bits.ue()?;
    bits.ue()?;
    slice.pps = bits.ue()?;
    if sps.separate_colour_plane {
        bits.u(2)?;
    }
    slice.frame_num = bits.u(sps.log2_max_frame_num)?;
    if !sps.frame_mbs_only && bits.flag()? {
        bits.u(1)?;
    }
    if slice.idr {
        bits.ue()?;
    }
    if sps.poc_type == 0 {
        slice.poc_lsb = bits.u(sps.log2_max_poc_lsb)?;
    } else if sps.poc_type == 1 && !sps.delta_always_zero {
        slice.delta_poc = bits.se()?;
    }
    Some(slice)
}
