//! A submission's draw command buffers, run one after another on its one memory
//! (`executor/submission.rs`), each read from guest memory with its constant buffer.

use os::{CommandBuffer, GuestAccess};

use super::{Describing, read, read_constants};
use crate::model::Error;
use crate::services::executor::Submission;
use crate::services::measured::{Span, spent};

/// Runs every buffer, stopping at the first that fails, which is named with its place.
pub(super) fn run_all(
    executor: &mut crate::Executor,
    buffers: &[(CommandBuffer, CommandBuffer)],
    submission: &Submission<'_>,
    renderer: &mut Describing<'_>,
    memory: &dyn GuestAccess,
) -> Result<(), Error> {
    for (index, (draw, constant)) in buffers.iter().enumerate() {
        let named = |error: Error| {
            let address = draw.address;
            Error::Submitted(format!(
                "draw command buffer {index} at {address:#x}: {error}"
            ))
        };
        let constants = spent(Span::CommandReads, || read_constants(constant, memory));
        let constants = constants.map_err(named)?;
        let words = spent(Span::CommandReads, || read(draw, memory))?;
        let pair = ((constant.address, constants), index + 1 < buffers.len());
        let ran = spent(Span::Packets, || {
            executor.run_in(&words, pair, submission, renderer)
        });
        if ran.is_err() {
            for line in executor.take_remaining(memory) {
                eprintln!("not run: {line}");
            }
        }
        ran.map_err(named)?;
    }
    Ok(())
}
