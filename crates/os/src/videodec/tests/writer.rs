//! Writes the headers of a small H.264 stream (Annex-B, emulation prevention included): an SPS
//! like the titles' movies' (High 4.2, 1920x1080, a VUI with the reorder depth), a PPS, and
//! slices that carry only the fields the display order reads.

#[derive(Default)]
pub(crate) struct Writer {
    bits: Vec<bool>,
}

impl Writer {
    pub(crate) fn u(&mut self, n: u32, value: u32) -> &mut Self {
        for at in (0..n).rev() {
            self.bits.push((value >> at) & 1 == 1);
        }
        self
    }

    pub(crate) fn ue(&mut self, value: u32) -> &mut Self {
        let code = u64::from(value) + 1;
        let width = 64 - code.leading_zeros();
        self.u(width - 1, 0);
        for at in (0..width).rev() {
            self.bits.push((code >> at) & 1 == 1);
        }
        self
    }

    pub(crate) fn se(&mut self, value: i32) -> &mut Self {
        let code = if value > 0 {
            2 * value as u32 - 1
        } else {
            2 * value.unsigned_abs()
        };
        self.ue(code)
    }

    /// The unit with its start code, header byte and RBSP trailing bits.
    pub(crate) fn nal(&mut self, header: u8) -> Vec<u8> {
        self.bits.push(true);
        while !self.bits.len().is_multiple_of(8) {
            self.bits.push(false);
        }
        let mut out = vec![0, 0, 0, 1, header];
        let mut zeros = 0;
        for chunk in self.bits.chunks(8) {
            let byte = chunk
                .iter()
                .fold(0u8, |acc, &bit| (acc << 1) | u8::from(bit));
            if zeros >= 2 && byte <= 3 {
                out.push(3);
                zeros = 0;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            out.push(byte);
        }
        out
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Params {
    pub(crate) poc_type: u32,
    pub(crate) reorder: Option<u32>,
    pub(crate) scaling_list: bool,
}

pub(crate) const LOG2_FRAME_NUM: u32 = 4;
pub(crate) const LOG2_POC_LSB: u32 = 6;

pub(crate) fn sps(params: Params) -> Vec<u8> {
    let mut w = Writer::default();
    w.u(8, 100).u(8, 0).u(8, 42).ue(0);
    w.ue(1)
        .ue(0)
        .ue(0)
        .u(1, 0)
        .u(1, u32::from(params.scaling_list));
    if params.scaling_list {
        // The first 4x4 list present (all deltas 0 but one), the other seven absent.
        w.u(1, 1).se(5);
        for _ in 1..16 {
            w.se(0);
        }
        w.u(7, 0);
    }
    w.ue(LOG2_FRAME_NUM - 4).ue(params.poc_type);
    match params.poc_type {
        0 => {
            w.ue(LOG2_POC_LSB - 4);
        }
        1 => {
            // Reference offsets 2 a frame, non-reference -1: counts follow frame_num.
            w.u(1, 0).se(-1).se(0).ue(1).se(2);
        }
        _ => {}
    }
    w.ue(4).u(1, 0).ue(119).ue(67).u(1, 1).u(1, 1);
    w.u(1, 1).ue(0).ue(0).ue(0).ue(4);
    match params.reorder {
        Some(reorder) => {
            w.u(1, 1).u(1, 0).u(1, 0).u(1, 0).u(1, 0);
            w.u(1, 1).u(32, 100).u(32, 5994).u(1, 0);
            w.u(1, 0).u(1, 0).u(1, 0);
            w.u(1, 1)
                .u(1, 1)
                .ue(2)
                .ue(1)
                .ue(16)
                .ue(16)
                .ue(reorder)
                .ue(4);
        }
        None => {
            w.u(1, 0);
        }
    }
    w.nal(0x67)
}

pub(crate) fn pps() -> Vec<u8> {
    Writer::default().ue(0).ue(0).u(1, 1).nal(0x68)
}

/// One picture's first slice: `count` is its POC lsb (type 0) or delta (type 1).
pub(crate) fn slice(
    params: Params,
    idr: bool,
    reference: bool,
    frame_num: u32,
    count: u32,
) -> Vec<u8> {
    let mut w = Writer::default();
    w.ue(0)
        .ue(if idr { 7 } else { 5 })
        .ue(0)
        .u(LOG2_FRAME_NUM, frame_num);
    if idr {
        w.ue(0);
    }
    match params.poc_type {
        0 => {
            w.u(LOG2_POC_LSB, count);
        }
        1 => {
            w.se(count as i32);
        }
        _ => {}
    }
    // Slice data stand-in with runs of zero bytes, so emulation prevention is exercised.
    w.u(24, 0).u(8, 1).u(24, 0).u(8, 2);
    let header = (if reference { 0x60 } else { 0 }) | if idr { 5 } else { 1 };
    w.nal(header)
}

/// An access unit; an IDR one carries the parameter sets first.
pub(crate) fn access_unit(
    params: Params,
    idr: bool,
    reference: bool,
    num: u32,
    count: u32,
) -> Vec<u8> {
    let mut au = Vec::new();
    if idr {
        au.extend(sps(params));
        au.extend(pps());
    }
    au.extend(slice(params, idr, reference, num, count));
    au
}
