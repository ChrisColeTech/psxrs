//! The flip request at the end of a submit-and-flip's last draw command buffer. The title's
//! SDK leaves a 64-word NOP there (`0xc03e1000`) whose first data word says what the flip
//! should also do; the driver rewrites it in place: a write of 1 to the flipped buffer's label
//! (the surface is locked until its flip completes), a NOP marked as a patched flip, and, by
//! the request's kind, a label write or an end-of-pipe event built from the request's words.
//! reference-matched: shadPS4Plus `gnmdriver/gnmdriver.cpp:2053-2133` (`PatchFlipRequest`),
//! `video_core/amdgpu/pm4_cmds.h:233-246` (the payload words).

use crate::RegistryError;
use crate::gnm_packets::{NOP, header};

/// The request occupies the buffer's last 64 words.
pub(crate) const WORDS: usize = 64;
const REQUEST: u32 = 0xc03e_1000;
const WRITE_DATA: u32 = 0x37;
const EVENT_WRITE_EOP: u32 = 0x47;
const PATCHED_FLIP: u32 = 0x6875_0776;
const PREPARE_FLIP: u32 = 0x6875_0777;
const PREPARE_FLIP_LABEL: u32 = 0x6875_0778;
const PREPARE_FLIP_INTERRUPT: u32 = 0x6875_0780;
const PREPARE_FLIP_INTERRUPT_LABEL: u32 = 0x6875_0781;
/// A write-data control word: the destination is memory, the write is confirmed.
const TO_MEMORY: u32 = 0x500;

fn refuse(detail: String) -> RegistryError {
    RegistryError::new("Unimplemented", "sceGnmSubmitAndFlipCommandBuffers", detail)
}

/// Rewrites the request (`words`, the buffer's last 64) for a flip whose label is at `label`.
pub(crate) fn patch(words: &mut [u32], label: u64) -> Result<(), RegistryError> {
    if words.len() != WORDS || words[0] != REQUEST {
        let found = words.first().copied().unwrap_or(0);
        return Err(refuse(format!(
            "the last draw buffer does not end in a flip request (found {found:#x})"
        )));
    }
    let request: [u32; 7] = [
        words[0], words[1], words[2], words[3], words[4], words[5], words[6],
    ];
    let kind = request[1];
    if kind == PREPARE_FLIP_LABEL && request[2] & 3 != 0 {
        return Err(refuse(
            "a flip label address that is not aligned".to_owned(),
        ));
    }
    let label = label & !3;
    let lock = [TO_MEMORY, label as u32, (label >> 32) as u32, 1];
    words[0] = header(WRITE_DATA, 4, 0);
    words[1..5].copy_from_slice(&lock);
    let interrupt = (request[5] & 0x3f) + TO_MEMORY + (request[6] & 0x3f) * 0x1000;
    let (filler, tail): (u32, Vec<u32>) = match kind {
        PREPARE_FLIP => (0x3a, Vec::new()),
        PREPARE_FLIP_LABEL => {
            let write = [TO_MEMORY, request[2] & !3, request[3], request[4]];
            let mut tail = vec![header(WRITE_DATA, 4, 0)];
            tail.extend(write);
            (0x35, tail)
        }
        PREPARE_FLIP_INTERRUPT_LABEL => {
            let data = (request[3] & 0xffff) | 0x2200_0000;
            let event = [interrupt, request[2] & !3, data, request[4], 0];
            let mut tail = vec![header(EVENT_WRITE_EOP, 5, 0)];
            tail.extend(event);
            (0x34, tail)
        }
        PREPARE_FLIP_INTERRUPT => {
            let mut tail = vec![header(EVENT_WRITE_EOP, 5, 0)];
            tail.extend([interrupt, 0, 0x0100_0000, 0, 0]);
            (0x34, tail)
        }
        other => return Err(refuse(format!("flip request kind {other:#x}"))),
    };
    words[5] = header(NOP, filler, 0);
    words[6] = PATCHED_FLIP;
    let start = WORDS - tail.len();
    words[start..].copy_from_slice(&tail);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patched(kind: u32) -> Vec<u32> {
        let mut words = vec![0xdead_beef; WORDS];
        let request = [REQUEST, kind, 0x2000_1003, 0x7_0002, 0x1234, 0x45, 0x47];
        words[..7].copy_from_slice(&request);
        patch(&mut words, 0x2_3000_0013).expect("patch");
        words
    }

    /// A plain request: the label lock, then one patched-flip NOP over the other 59 words.
    #[test]
    fn a_plain_request_locks_the_label() {
        let plain = patched(PREPARE_FLIP);
        assert_eq!(plain[..5], [0xc003_3700, 0x500, 0x3000_0010, 2, 1]);
        assert_eq!(plain[5..7], [0xc039_1000, PATCHED_FLIP]);
        assert!(plain[7..].iter().all(|word| *word == 0xdead_beef));
    }

    #[test]
    fn interrupts_and_labels_are_built_from_the_request() {
        let interrupt = patched(PREPARE_FLIP_INTERRUPT);
        assert_eq!(interrupt[5..7], [0xc033_1000, PATCHED_FLIP]);
        let event = 5 + 0x500 + 7 * 0x1000;
        assert_eq!(interrupt[58..], [0xc004_4700, event, 0, 0x0100_0000, 0, 0]);
        let both = patched(PREPARE_FLIP_INTERRUPT_LABEL);
        let data = 0x2200_0002;
        assert_eq!(
            both[58..],
            [0xc004_4700, event, 0x2000_1000, data, 0x1234, 0]
        );
        let mut words = vec![0; WORDS];
        words[..3].copy_from_slice(&[REQUEST, PREPARE_FLIP_LABEL, 0x2000_1000]);
        words[3..5].copy_from_slice(&[7, 0x99]);
        assert!(patch(&mut words, 0x10).is_ok());
        assert_eq!(words[5..7], [0xc034_1000, PATCHED_FLIP]);
        assert_eq!(words[59..], [0xc003_3700, 0x500, 0x2000_1000, 7, 0x99]);
        words[0] = 0xc03e_1001;
        assert!(patch(&mut words, 0x10).is_err(), "not a flip request");
    }
}
