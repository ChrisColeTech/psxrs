//! Which timer a packet of the draw stream has, and which points it is.

use super::kinds::{Point, Span};
use super::{dispatch_cost, on, spent, with};
use crate::constants::opcodes::*;

/// Executes a packet of the draw stream as `work`.
pub(crate) fn packet<E>(
    opcode: u8,
    body: &[u32],
    work: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    if !on() {
        return work();
    }
    let run = || timed(opcode, body, work);
    if dispatch_cost::enabled() {
        dispatch_cost::packet(opcode, body, run)
    } else {
        run()
    }
}

pub(super) fn timed<T>(opcode: u8, body: &[u32], work: impl FnOnce() -> T) -> T {
    let span = match opcode {
        DRAW_INDEX_2 | DRAW_INDEX_OFFSET_2 | DRAW_INDEX_AUTO => Span::Draws,
        DMA_DATA => Span::Dma,
        WRITE_DATA => Span::DataWrites,
        EVENT_WRITE_END_OF_PIPE | EVENT_WRITE_END_OF_SHADER => Span::Fences,
        WAIT_REGISTER_OR_MEMORY => Span::MemoryWaits,
        INCREMENT_DRAW_COUNTER | WAIT_ON_CONSTANT_COUNTER => Span::ConstantEngine,
        DISPATCH_DIRECT => Span::Dispatches,
        SET_CONFIG_REGISTER
        | SET_SHADER_REGISTER
        | SET_CONTEXT_REGISTER
        | SET_USER_CONFIG_REGISTER => Span::RegisterWrites,
        ACQUIRE_MEMORY | EVENT_WRITE | PFP_SYNC_ME => {
            let point = match opcode {
                ACQUIRE_MEMORY => Point::Cache,
                EVENT_WRITE => Point::Event,
                _ => Point::Sync,
            };
            with(|open| open.point(point));
            return work();
        }
        _ => return work(),
    };
    let result = spent(span, work);
    with(|open| match span {
        Span::MemoryWaits => open.point(Point::Wait),
        Span::Fences => {
            open.point(Point::Fence);
            let raises = body.get(2).is_some_and(|control| control >> 24 & 3 != 0);
            if opcode == EVENT_WRITE_END_OF_PIPE && raises {
                open.point(Point::Interrupt);
            }
        }
        _ => {}
    });
    result
}
