//! libSceGnmDriver's `...ForWorkload` submit forms and the flip-done wait packet. The workload
//! word shifts every buffer field by one, and the flip handle/index/argument are the first stack
//! words; `sceGnmInsertWaitFlipDone` writes a WaitRegMem packet polling the port's buffer label.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:2388-2439` (submit and flip for a
//! workload), `:2441-2476` (submit for a workload), `:1198-1216` (wait flip done).

use std::sync::Arc;

use crate::gnm_packets::{header, read, write};
use crate::gnm_submit::{LIBRARY, Submit};
use crate::gnm_submit_buffers::{INVALID_BUFFERS, Pairs, pairs_from};
use crate::video_out_constants::{FLIP_QUEUE_FULL, HANDLE, INVALID_HANDLE};
use crate::video_out_port::is_port;
use crate::{Args, CommandBuffer, GraphicsEvent, Registry, RegistryError, Value};

const FLIP_FULL: u64 = 0x80d1_1081;
/// The `WaitRegMem` opcode of a flip-done wait packet.
const WAIT_REG_MEM: u32 = 0x3c;

pub(crate) fn register(registry: &mut Registry, state: &Arc<Submit>) -> Result<(), RegistryError> {
    let submit = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "jRcI8VcgTz4",
        "sceGnmSubmitCommandBuffersForWorkload",
        6,
        Arc::new(move |args| submit.submit_workload(args).map(Value::Integer)),
    )?;
    let flip = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "Ga6r7H6Y0RI",
        "sceGnmSubmitAndFlipCommandBuffersForWorkload",
        10,
        Arc::new(move |args| flip.submit_and_flip_workload(args).map(Value::Integer)),
    )?;
    let wait = Arc::clone(state);
    registry.register_with_arity(
        LIBRARY,
        "1qXLHIpROPE",
        "sceGnmInsertWaitFlipDone",
        4,
        Arc::new(move |args| wait.wait_flip_done(args).map(Value::Integer)),
    )?;
    for (nid, name, arity) in [
        ("bX5IbRvECXk", "sceGnmDingDong", 2),
        ("byXlqupd8cE", "sceGnmDingDongForWorkload", 3),
    ] {
        let ding = Arc::clone(state);
        registry.register_with_arity(
            LIBRARY,
            nid,
            name,
            arity,
            Arc::new(move |args| ding.ding_dong(args).map(Value::Integer)),
        )?;
    }
    Ok(())
}

impl Submit {
    /// The `...ForWorkload` flip form: the workload word shifts every field by one, so the
    /// handle, buffer index and flip argument are the first stack words.
    pub(crate) fn submit_and_flip_workload(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let buffers = match pairs_from(args, 1)? {
            Ok(buffers) => buffers,
            Err(code) => return Ok(code),
        };
        let stack = |index| args.stack(index).unwrap_or(0);
        self.flip_submit(
            args,
            &buffers,
            stack(0) as u32,
            stack(1) as u32 as i32,
            stack(3) as i64,
        )
    }

    /// The same, without a flip, for `sceGnmSubmitCommandBuffersForWorkload`.
    pub(crate) fn submit_workload(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        match pairs_from(args, 1)? {
            Ok(buffers) => self.run(args, &buffers).map(|()| 0),
            Err(code) => Ok(code),
        }
    }

    /// `sceGnmInsertWaitFlipDone(cmdbuf, size, vo_handle, buf_idx)`: a WaitRegMem packet that
    /// polls the port's buffer label. A reservation other than 7 words or a closed port answers
    /// -1.
    pub(crate) fn wait_flip_done(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let buffer = args.integer(0).unwrap_or(0);
        let size = args.integer(1).unwrap_or(0) as u32;
        let buffer_index = args.integer(3).unwrap_or(0);
        if buffer == 0 || size != 7 {
            return Ok(u64::from(u32::MAX));
        }
        let port = self.video.port()?;
        if !is_port(args, 2) || port.labels == 0 {
            return Ok(u64::from(u32::MAX));
        }
        let address = (port.labels + buffer_index * 8) & !3;
        let words = [
            header(WAIT_REG_MEM, 6, 0),
            0x13,
            address as u32,
            (address >> 32) as u32,
            0,
            0xffff_ffff,
            10,
        ];
        write(args, buffer, &words)?;
        Ok(0)
    }

    /// The shared flip: patch the last buffer's flip request, submit, then flip the port.
    pub(crate) fn flip_submit(
        &self,
        args: &dyn Args,
        buffers: &Pairs,
        handle: u32,
        index: i32,
        argument: i64,
    ) -> Result<u64, RegistryError> {
        let Some((last, _)) = buffers.last() else {
            return Ok(INVALID_BUFFERS);
        };
        if u64::from(handle) != HANDLE {
            return Ok(INVALID_HANDLE);
        }
        match crate::video_out_flip::accepted(&self.video, index)? {
            Err(FLIP_QUEUE_FULL) => return Ok(FLIP_FULL),
            Err(code) => return Ok(code),
            Ok(_) => {}
        }
        let request = crate::gnm_flip_request::WORDS;
        let end = last.address + u64::from(last.bytes);
        let (Some(at), Ok(slot)) = (end.checked_sub(request as u64 * 4), u64::try_from(index))
        else {
            let detail = format!("a flip of buffer {index} from a {}-byte buffer", last.bytes);
            let name = "sceGnmSubmitAndFlipCommandBuffers";
            return Err(RegistryError::new("Unimplemented", name, detail));
        };
        let mut words = read(args, at, request)?;
        let labels = self.video.port()?.labels;
        crate::gnm_flip_request::patch(&mut words, labels + slot * 8)?;
        write(args, at, &words)?;
        self.run(args, buffers)?;
        crate::video_out_flip::submit(&self.video, index, argument, true)
    }

    /// `sceGnmDingDong(vqid, next_offs_dw)`: submits the ASC ring from the offset last seen up to
    /// `next_offs_dw` (wrapping the ring), then records the new offset. A vqueue of 0 is a no-op.
    /// reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:289-340`.
    pub(crate) fn ding_dong(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let vqid = args.integer(0).unwrap_or(0) as u32;
        let next = args.integer(1).unwrap_or(0) as u32;
        if vqid == 0 {
            return Ok(0);
        }
        let Some(ring) = self.driver.compute.ring(vqid) else {
            return Ok(0);
        };
        let end = if next != 0 { next } else { ring.size_dw };
        let mut spans: Vec<(u64, u32)> = Vec::new();
        let mut offset = ring.next.min(ring.size_dw);
        if end < offset {
            spans.push((ring.base + u64::from(offset) * 4, ring.size_dw - offset));
            offset = 0;
        }
        if end > offset {
            spans.push((ring.base + u64::from(offset) * 4, end - offset));
        }
        self.driver.compute.set_next(vqid, next)?;
        let pairs: Pairs = spans
            .iter()
            .map(|(address, words)| {
                (
                    CommandBuffer {
                        address: *address,
                        bytes: *words * 4,
                    },
                    CommandBuffer {
                        address: 0,
                        bytes: 0,
                    },
                )
            })
            .collect();
        for event in self.video.host.submit(&pairs, &*self.video.memory)? {
            let GraphicsEvent::EndOfPipe { ident } = event;
            self.driver.raise(ident)?;
        }
        if let Some(packet) = ring.read_offset_write(next) {
            self.video.host.execute(&packet, &*self.video.memory)?;
        }
        Ok(0)
    }
}
