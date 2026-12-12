//! What the stream so far says about each access unit's place in display order: its parameter
//! sets are kept, its first slice's header read and its order count taken. An IDR picture
//! starts a new run (`epoch`): every earlier picture is shown before it.

use std::collections::HashMap;

use super::bits::nal_units;
use super::h264::{self, Sps};
use super::poc::Counter;

const NAL_SLICE: u8 = 1;
const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;

/// An access unit's display-order key and how many pictures may wait for a later one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) order: (u64, i64),
    pub(crate) reorder: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Stream {
    sps: HashMap<u32, Sps>,
    pps: HashMap<u32, u32>,
    counter: Counter,
    epoch: u64,
}

impl Stream {
    /// The unit's place, or `None` when it holds no slice whose parameter sets are known.
    pub(crate) fn place(&mut self, au: &[u8]) -> Option<Place> {
        for unit in nal_units(au) {
            let (&header, payload) = unit.split_first()?;
            match header & 0x1f {
                NAL_SPS => {
                    if let Some((id, sps)) = h264::sps(payload) {
                        self.sps.insert(id, sps);
                    }
                }
                NAL_PPS => {
                    if let Some((id, sps)) = h264::pps(payload) {
                        self.pps.insert(id, sps);
                    }
                }
                NAL_SLICE | NAL_IDR => return self.slice(header, payload),
                _ => {}
            }
        }
        None
    }

    fn slice(&mut self, header: u8, payload: &[u8]) -> Option<Place> {
        let sps_id = self.pps.get(&h264::slice_pps(payload)?)?;
        let sps = self.sps.get(sps_id)?;
        let slice = h264::slice(header, payload, sps)?;
        if slice.idr {
            self.epoch += 1;
        }
        let poc = self.counter.next(sps, &slice);
        Some(Place {
            order: (self.epoch, poc),
            reorder: sps.reorder,
        })
    }

    /// Back to the start of a stream: the parameter sets are kept, the count starts again.
    pub(crate) fn reset(&mut self) {
        self.counter = Counter::default();
        self.epoch += 1;
    }
}
