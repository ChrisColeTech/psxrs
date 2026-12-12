//! The tail of an SPS that holds the reorder depth: the VUI's bitstream restriction
//! (H.264 §E.1.1, §E.1.2) and, without one, the level's DPB size (Table A-1).

use super::bits::Bits;

/// The decoded picture buffer's largest size in frames (§A.3.1 item h).
pub(crate) const MAX_DPB_FRAMES: u32 = 16;

/// Past `frame_mbs_only_flag`: the VUI's `max_num_reorder_frames`, when it is there.
pub(crate) fn reorder(bits: &mut Bits, frame_mbs_only: bool) -> Option<u32> {
    if !frame_mbs_only {
        bits.u(1)?;
    }
    bits.u(1)?;
    if bits.flag()? {
        (0..4).try_for_each(|_| bits.ue().map(drop))?;
    }
    if !bits.flag()? {
        return None;
    }
    if bits.flag()? && bits.u(8)? == 255 {
        bits.u(32)?;
    }
    if bits.flag()? {
        bits.u(1)?;
    }
    if bits.flag()? {
        bits.u(4)?;
        if bits.flag()? {
            bits.u(24)?;
        }
    }
    if bits.flag()? {
        bits.ue()?;
        bits.ue()?;
    }
    if bits.flag()? {
        bits.u(32)?;
        bits.u(32)?;
        bits.u(1)?;
    }
    let nal_hrd = bits.flag()?;
    if nal_hrd {
        skip_hrd(bits)?;
    }
    let vcl_hrd = bits.flag()?;
    if vcl_hrd {
        skip_hrd(bits)?;
    }
    if nal_hrd || vcl_hrd {
        bits.u(1)?;
    }
    bits.u(1)?;
    if !bits.flag()? {
        return None;
    }
    bits.u(1)?;
    (0..4).try_for_each(|_| bits.ue().map(drop))?;
    bits.ue()
}

fn skip_hrd(bits: &mut Bits) -> Option<()> {
    let count = bits.ue()? + 1;
    bits.u(8)?;
    for _ in 0..count.min(32) {
        bits.ue()?;
        bits.ue()?;
        bits.u(1)?;
    }
    bits.u(20).map(drop)
}

/// `MaxDpbFrames` from Table A-1's `MaxDpbMbs` for the level and the frame size in macroblocks.
pub(crate) fn level_dpb_frames(level: u32, frame_mbs: u32) -> u32 {
    let max_dpb_mbs = match level {
        0..=10 => 396,
        11 => 900,
        12 | 13 | 20 => 2376,
        21 => 4752,
        22 | 30 => 8100,
        31 => 18000,
        32 => 20480,
        40 | 41 => 32768,
        42 => 34816,
        50 => 110_400,
        51 | 52 => 184_320,
        _ => 696_320,
    };
    (max_dpb_mbs / frame_mbs.max(1)).clamp(1, MAX_DPB_FRAMES)
}
