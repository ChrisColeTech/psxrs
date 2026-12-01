//! The entry count of a relative table no compare bounds. The compiler drops a switch's range
//! check when it knows the range (GTA VI `0x140c7797b`: `shr r10d,29; cmp r10d,5; je special`,
//! six entries), so the table itself is the evidence: its entries run on while each leads into
//! the function the unwind record gives the jump, to code that decodes and agrees with the
//! instructions known already, and end where another table the code uses begins. The code
//! behind the accepted entries is read before the next one, so a table only they lead to (a
//! switch in an arm, laid out right after this one) ends it too.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, Mnemonic};

use crate::constants::MAX_JUMP_TABLE_ENTRIES;
use crate::formats::address;
use crate::model::ElfImage;

/// The code read so far, on top of what discovery decoded.
struct Reading<'a> {
    image: &'a ElfImage,
    data: &'a [u8],
    decoded: &'a BTreeMap<u64, usize>,
    function: Range<u64>,
    local: BTreeMap<u64, usize>,
    /// The addresses the code read here loads.
    loaded: BTreeSet<u64>,
}

/// How many entries the table at `table` behind the jump has, and whether it ends where another
/// address the code loads (`loaded`) begins. None without an unwind record or any entry.
pub fn entries(
    (image, data): (&ElfImage, &[u8]),
    decoded: &BTreeMap<u64, usize>,
    loaded: &BTreeSet<u64>,
    (jump, table): (u64, u64),
) -> Option<(usize, bool)> {
    let function = image
        .fdes
        .iter()
        .map(|fde| fde.start..fde.start.saturating_add(fde.size))
        .filter(|range| range.contains(&jump))
        .min_by_key(|range| range.end - range.start)?;
    let mut reading = Reading {
        image,
        data,
        decoded,
        function,
        local: BTreeMap::new(),
        loaded: BTreeSet::new(),
    };
    let mut count = 0;
    let mut ended = false;
    while count < MAX_JUMP_TABLE_ENTRIES {
        let at = table + count as u64 * 4;
        let begins = |known: &BTreeSet<u64>| known.range(table + 1..=at).next().is_some();
        ended = count > 0 && (begins(loaded) || begins(&reading.loaded));
        if ended {
            break;
        }
        let Ok(raw) = address::virtual_bytes(image, data, at, 4, "jump table entry") else {
            break;
        };
        let offset = i32::from_le_bytes(raw.try_into().ok()?);
        if reading
            .follow(table.wrapping_add_signed(offset.into()))
            .is_none()
        {
            break;
        }
        count += 1;
    }
    (count > 0).then_some((count, ended))
}

impl Reading<'_> {
    /// Reads the code from `target` along every direct edge inside the function. None when the
    /// target is outside it, or the code does not decode or begins inside an instruction.
    fn follow(&mut self, target: u64) -> Option<()> {
        if !self.function.contains(&target) {
            return None;
        }
        let mut found = BTreeMap::new();
        let mut loaded = BTreeSet::new();
        let mut pending = vec![target];
        while let Some(start) = pending.pop() {
            let mut at = start;
            while self.function.contains(&at) && !found.contains_key(&at) {
                if self.known(at) {
                    break;
                }
                let code = address::executable_bytes(self.image, self.data, at)?;
                let instruction = Decoder::with_ip(64, code, at, DecoderOptions::NONE).decode();
                let end = instruction.next_ip();
                if instruction.is_invalid() || self.inside(&found, at, end) {
                    return None;
                }
                found.insert(at, instruction.len());
                loaded.extend(loaded_address(&instruction));
                match instruction.flow_control() {
                    FlowControl::ConditionalBranch => {
                        pending.push(instruction.near_branch_target())
                    }
                    FlowControl::UnconditionalBranch => {
                        pending.push(instruction.near_branch_target());
                        break;
                    }
                    FlowControl::IndirectBranch
                    | FlowControl::Return
                    | FlowControl::Interrupt
                    | FlowControl::Exception => break,
                    _ => {}
                }
                at = end;
            }
        }
        self.local.extend(found);
        self.loaded.extend(loaded);
        Some(())
    }

    fn known(&self, at: u64) -> bool {
        self.decoded.contains_key(&at) || self.local.contains_key(&at)
    }

    /// Whether an instruction at `[at, end)` shares bytes with another one.
    fn inside(&self, found: &BTreeMap<u64, usize>, at: u64, end: u64) -> bool {
        [self.decoded, &self.local, found].iter().any(|known| {
            let previous = known.range(..at).next_back();
            previous.is_some_and(|(start, size)| start + *size as u64 > at)
                || known.range(at + 1..end).next().is_some()
        })
    }
}

/// The address `lea reg, [rip + address]` loads.
pub fn loaded_address(instruction: &Instruction) -> Option<u64> {
    (instruction.mnemonic() == Mnemonic::Lea && instruction.is_ip_rel_memory_operand())
        .then(|| instruction.ip_rel_memory_address())
}
