//! A host publication after full checked completion. A sent-run fence alone cannot tell
//! whether the shared wave status has a fault. Never enqueue this word as a device label.

use super::{Error, Ordered, Renderer};
use crate::services::flushes::Flush;

const CS_DONE: u32 = 0x62f;
const LOW_AFTER_CONFIRM: u32 = 1 << 29 | 3 << 24;

/// `reads_done` has drained the binding thread. Only a refusal before taking the word
/// may go through the ordinary packet path. Keep the stream here until the host publishes:
/// even the next dispatch may read the word, without naming it in a descriptor.
pub(super) fn land(
    body: &[u32],
    memory: &Ordered<'_>,
    renderer: &mut dyn Renderer,
) -> Result<bool, Error> {
    let &[CS_DONE, LOW_AFTER_CONFIRM, low, high, value, 0] = body else {
        return Ok(false);
    };
    if low & 3 != 0 || high > 0xff {
        return Ok(false);
    }
    let at = u64::from(low) | u64::from(high) << 32;
    let failed = |error: os::RegistryError| Error::command(0, error.to_string());
    let Some(publish) = memory.memory.release_word(at).map_err(failed)? else {
        return Ok(false);
    };
    let range = Some((at, 4));
    renderer.dispatches_done()?;
    memory.wait_release()?;
    renderer.guest_writing(range)?;
    renderer.finish(Flush::EndOfShader)?;
    memory.before_release(at)?;
    publish(value).map_err(failed)?;
    renderer.guest_wrote(range);
    Ok(true)
}

#[cfg(test)]
#[path = "tests/checked_release.rs"]
mod tests;
