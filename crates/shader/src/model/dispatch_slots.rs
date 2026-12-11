//! Stores at a slot a counter gave (`Place::Slot`, `translate/gfx10/slot_store.rs`): the
//! record's index is what a buffer `add` with `glc` found, plus a word. The module runs each
//! only where the console's range check keeps it (`dispatch_updates.rs` matches the rule to the
//! V#), so out of range they do what the console does. No two threads get one slot when:
//! - the counter is one dword every thread names alike, which the module's range rule always
//!   keeps (else every lane would find 0);
//! - every update there is an add of a constant of 1 or more: the counter only grows, by at
//!   least one a number, so the numbers each thread takes are its own (it would take 2^32
//!   numbers in one dispatch to wrap);
//! - every slot store through one binding counts at that dword and adds the same word, the
//!   same for every thread, to its number;
//! - a record's dwords are inside its stride (the range rule), so two records share no byte.
//!
//! One thread's own stores at its slot run in program order, as any thread's stores through
//! one binding.

use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::MemoryRange;
use super::dispatch_module::{DispatchModule, Threads, refuse};
use super::dispatch_updates::kept_alike;
use super::memory_access::{MemoryAccess, Place};
use super::thread_address::{AXES, ThreadAddresses};
use super::{Error, Generation, TexelAtomic, ValueId};
use crate::constants::DWORD_BYTES;

const DWORD: u32 = DWORD_BYTES as u32;

/// Where a thread's slot store is: the counter (its binding and dword number) and the word
/// added to the number it took.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SlotPlace {
    counter: (u32, u32),
    plus: u32,
}

/// One update of the counter's binding: its kind, byte, offset in the record, word combined,
/// and what it found.
struct Update {
    op: TexelAtomic,
    byte: Option<u32>,
    inside: Option<u32>,
    indexed: bool,
    value: Option<u32>,
    result: Option<ValueId>,
}

impl Update {
    /// Whether it takes numbers at dword `dword`: an add of a constant of 1 or more there.
    fn counts_at(&self, dword: u32) -> bool {
        let adds = self.op == TexelAtomic::Add && self.value.is_some_and(|value| value >= 1);
        adds && self.byte.is_some_and(|byte| byte / DWORD == dword)
    }
}

impl DispatchModule {
    /// Checks one slot store (the module's doc) and answers where it is.
    pub(super) fn check_slot(
        &self,
        access: &MemoryAccess,
        range: MemoryRange,
        descriptors: &Descriptors,
        at: (&ThreadAddresses, &Threads),
    ) -> Result<SlotPlace, Error> {
        let (Place::Slot { byte, result, plus }, Some((_, inside))) = (access.place, access.record)
        else {
            return refuse("a slot store without its record");
        };
        let what = "a store at a slot";
        kept_alike(
            what,
            (access.binding, range),
            descriptors,
            (byte, inside, true),
            at,
        )?;
        let constant = |id: ValueId| {
            let found = at.0.get(id).filter(|address| address.factors == [0; AXES]);
            found.map(|address| address.base)
        };
        let plus = match plus {
            None => 0,
            Some(id) => constant(id).map_or_else(
                || refuse("the word added to a slot's number may differ between threads"),
                Ok,
            )?,
        };
        let updates: Vec<(u32, Update)> = (self.accesses.iter())
            .filter_map(|access| match access.place {
                Place::Update {
                    op,
                    byte,
                    inside,
                    indexed,
                    value,
                    result,
                } => Some((
                    access.binding,
                    Update {
                        op,
                        byte: constant(byte),
                        inside: constant(inside),
                        indexed,
                        value: constant(value),
                        result,
                    },
                )),
                _ => None,
            })
            .collect();
        let found = updates.iter().find(|(_, it)| it.result == Some(result));
        let Some((binding, counter)) = found else {
            return refuse("a slot's number comes from no buffer update");
        };
        let Some(dword) = counter.byte.map(|byte| byte / DWORD) else {
            return refuse("a slot's counter may be at a different dword for each thread");
        };
        if !counter.counts_at(dword) {
            return refuse("a slot's counter is not an add of a constant of 1 or more");
        }
        if !always_kept(counter, descriptors.shape(*binding), self.generation) {
            let shape = descriptors.shape(*binding);
            let words = descriptors
                .buffers
                .iter()
                .find(|buffer| buffer.0 == *binding)
                .map(|buffer| buffer.1);
            let text = format!(
                "a slot's counter may be out of its V#'s range (V# {shape:?}, words {words:08x?}, \
                 dword {dword}, counter byte {:?} inside {:?} indexed {} of binding {binding})",
                counter.byte, counter.inside, counter.indexed
            );
            return refuse(text);
        }
        let others = updates.iter().filter(|(other, _)| other == binding);
        let apart = |update: &Update| update.byte.is_some_and(|byte| byte / DWORD != dword);
        if !others
            .into_iter()
            .all(|(_, it)| it.counts_at(dword) || apart(it))
        {
            return refuse("an update of another kind may reach a slot's counter");
        }
        Ok(SlotPlace {
            counter: (*binding, dword),
            plus,
        })
    }
}

/// Whether the module's range rule (`translate/buffer_atomic.rs`) keeps the counter's
/// dword: its byte, offset and index are the same for every thread.
fn always_kept(counter: &Update, shape: Option<(u32, u32)>, generation: Generation) -> bool {
    let (Some((stride, records)), Some(byte), Some(inside)) = (shape, counter.byte, counter.inside)
    else {
        return false;
    };
    let (byte, inside, stride, records) = (
        u64::from(byte),
        u64::from(inside),
        u64::from(stride),
        u64::from(records),
    );
    let dword = u64::from(DWORD);
    // gfx7's V# has no range check: the whole buffer's size bounds the access.
    if generation == Generation::Gfx7 {
        return byte + dword <= stride.max(1) * records;
    }
    if stride == 0 {
        return byte + dword <= records;
    }
    let index = match counter.indexed {
        true if byte >= inside && (byte - inside).is_multiple_of(stride) => {
            (byte - inside) / stride
        }
        true => return false,
        false => 0,
    };
    index < records && inside + dword <= stride
}
