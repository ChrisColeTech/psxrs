//! Packet side effects and completion boundaries, shared by nested and paired streams.
use super::written::written;
use super::{Executor, Ordered, Renderer, memory, needs_draws_done, transfers};
use crate::constants::opcodes::*;
use crate::formats::pm4;
use crate::model::Error;
use crate::services::platform::release;
use os::GraphicsEvent;

#[path = "checked_release.rs"]
mod checked_release;

#[cfg(test)]
#[path = "tests/gds_queued.rs"]
mod gds_queued;

impl Executor {
    pub(super) fn operation(
        &mut self,
        opcode: u8,
        predicated: bool,
        body: &[u32],
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let stop = |reason: String| Error::command(0, reason);
        let registers = pm4::register_write(opcode, body);
        // Draws handed off read their memory before anything may write it or wait for it.
        if registers.is_none() && super::reads_order::waits_for_reads(opcode, body) {
            renderer.reads_done(super::reads_order::why(opcode))?;
        }
        // Dispatches in a row may run together; anything else may read or write what they
        // wrote, or wait for it.
        if let Some(write) = memory::queued_write(opcode, body) {
            // Older deferred writes there land first, and a draw that reads guest memory as it
            // runs goes first; then the device makes it, in order with the dispatches.
            for (address, bytes) in write.ranges() {
                memory.land(address, bytes)?;
            }
            let guest = write.writes_guest();
            for range in write.ranges().into_iter().filter(|_| guest) {
                renderer.guest_writing(Some(range))?;
            }
            if renderer.after_dispatches(write)? {
                transfers::queued(&write);
                if opcode == DMA_DATA {
                    renderer.guest_wrote(written(opcode, body));
                }
                return Ok(());
            }
        }
        if opcode == WAIT_REGISTER_OR_MEMORY {
            let queued = |address| renderer.queued_word(address);
            let met = super::wait_order::met_in_order(body, memory, queued)?;
            if release::enabled() {
                release::wait(body, met);
            }
            if met {
                return Ok(());
            }
        }
        if opcode == RELEASE_MEMORY && checked_release::land(body, memory, renderer)? {
            return Ok(());
        }
        if opcode == RELEASE_MEMORY
            && release::enabled()
            && let Some((address, bytes)) = written(opcode, body)
        {
            release::begin(body[1], address, bytes, memory.deferred_at(address, bytes));
        }
        if !matches!(opcode, DISPATCH_DIRECT | NOP) && registers.is_none() {
            renderer.dispatches_done()?;
        }
        if let Some(why) = needs_draws_done(opcode) {
            let flush = || renderer.finish(why).and_then(|()| memory.settle());
            crate::services::measured::spent(crate::services::measured::Span::WaitFlushes, flush)?;
        }
        let writes = match opcode {
            WRITE_DATA | DMA_DATA => written(opcode, body).is_none_or(|(_, count)| count > 0),
            EVENT_WRITE => written(opcode, body).is_some(),
            _ => false,
        };
        if writes {
            renderer.guest_writing(written(opcode, body))?;
        }
        if let Some((first, values)) = registers {
            return self
                .registers
                .write(first, values)
                .ok_or_else(|| stop(format!("registers from {first:#x} leave the file")));
        }
        match opcode {
            NOP | CONTEXT_CONTROL => Ok(()),
            // Draws have immutable host snapshots; device target uses retain their barriers.
            ACQUIRE_MEMORY | PFP_SYNC_ME => Ok(()),
            INCREMENT_DRAW_COUNTER => self.constants.draws_done(memory),
            WAIT_ON_CONSTANT_COUNTER => self.constants.catch_up(memory),
            CLEAR_STATE => self.registers.clear_context(),
            INDEX_TYPE | INDEX_BASE | INDEX_BUFFER_SIZE | NUM_INSTANCES => {
                self.index_state(opcode, body).map_err(stop)
            }
            DRAW_INDEX_2 | DRAW_INDEX_OFFSET_2 | DRAW_INDEX_AUTO => {
                let draw = self.draw(opcode, predicated, body).map_err(stop)?;
                renderer.draw(&self.registers, &draw, memory)
            }
            DRAW_INDIRECT | DRAW_INDEX_INDIRECT => {
                let draw = self.indirect_draw(opcode, body, memory).map_err(stop)?;
                match draw {
                    Some(draw) => renderer.draw(&self.registers, &draw, memory),
                    None => Ok(()),
                }
            }
            SET_BASE => self.set_base(body).map_err(stop),
            DISPATCH_DIRECT => {
                let dispatch = self.dispatch(body).map_err(stop)?;
                renderer.dispatch(&self.registers, &dispatch, memory)
            }
            DISPATCH_INDIRECT => Err(stop("DispatchIndirect is not executed yet".to_owned())),
            WRITE_DATA => {
                let stored = memory::write_data(body, memory).map_err(stop);
                if stored.is_ok() {
                    renderer.guest_wrote(written(opcode, body));
                }
                stored
            }
            DMA_DATA => {
                let (source, target) = transfers::gds_ranges(body).map_err(stop)?;
                if let Some(range) = source {
                    renderer
                        .gds_read(range.start as u64, &mut self.gds[range])
                        .map_err(|error| error.to_string())?;
                }
                let copied = transfers::dma_data(body, &mut self.registers, &mut self.gds, memory)
                    .map_err(stop);
                if copied.is_ok() {
                    if let Some(range) = target {
                        renderer
                            .gds_write(range.start as u64, &self.gds[range])
                            .map_err(|error| error.to_string())?;
                    }
                    renderer.guest_wrote(written(opcode, body));
                }
                copied
            }
            EVENT_WRITE => {
                memory::event(body, &mut self.occlusion, memory).map_err(stop)?;
                if let Some(range) = written(opcode, body) {
                    renderer.guest_wrote(Some(range));
                }
                Ok(())
            }
            EVENT_WRITE_END_OF_PIPE => {
                let body = Ordered::validate(body)?;
                let done = renderer.send(crate::services::flushes::Flush::EndOfPipe)?;
                // Its interrupt is raised when it lands (`deferred_carry.rs`).
                memory.push(body, done)
            }
            EVENT_WRITE_END_OF_SHADER => {
                let body = memory::end_of_shader(body).map_err(stop)?;
                let done = renderer.send(crate::services::flushes::Flush::EndOfShader)?;
                memory.push(body, done)
            }
            WAIT_REGISTER_OR_MEMORY => memory::wait(body, &self.registers, memory).map_err(stop),
            RELEASE_MEMORY => {
                if let Some(range) = memory::release_gds_range(body).map_err(stop)? {
                    renderer
                        .gds_read(range.start as u64, &mut self.gds[range])
                        .map_err(|error| error.to_string())?;
                }
                let interrupt = memory::release_mem(body, &self.gds, memory).map_err(stop)?;
                renderer.guest_wrote(written(opcode, body));
                if interrupt {
                    let ident = END_OF_PIPE_EVENT;
                    self.events.push(GraphicsEvent::EndOfPipe { ident });
                }
                Ok(())
            }
            other => {
                let name = pm4::opcode_name(other).unwrap_or("an unknown operation");
                Err(stop(format!("{name} ({other:#04x}) is not executed yet")))
            }
        }
    }
}
