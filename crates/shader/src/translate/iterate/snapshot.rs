//! What a loop body's translation starts from, so that a pass that found more loop variables
//! can be undone and the body translated again (`iterate.rs`). Everything a pass adds goes:
//! its values and effects, and its records in the program's lists (formatted loads, record
//! and byte accesses, slots, scalar loads, bounded reads, required words, built formats,
//! appends, guarded reads),
//! which hold the values' ids. Each list only grows, so its length marks where a pass began.

use std::collections::BTreeMap;

use crate::model::{SharedOp, ValueId};
use crate::translate::Translator;
use crate::translate::doubts::Doubts;
use crate::translate::registers::Registers;

/// How long each of the program's lists of records is.
#[derive(Clone, Copy)]
struct Lengths {
    formatted: usize,
    untyped: usize,
    records: usize,
    slots: usize,
    byte_reads: usize,
    scalar: usize,
    bounded: usize,
    range_checked: usize,
    requires: usize,
    built_formats: usize,
    reordered: usize,
    appends: usize,
    guarded: usize,
}

pub(super) struct Snapshot {
    values: usize,
    effects: usize,
    loops: usize,
    lengths: Lengths,
    registers: Registers,
    pending: BTreeMap<usize, Vec<ValueId>>,
    active: ValueId,
    pub doubts: Doubts,
    shared: (bool, Option<SharedOp>),
}

impl Translator<'_> {
    pub(super) fn snapshot(&self) -> Snapshot {
        let program = &self.program;
        Snapshot {
            values: program.values.len(),
            effects: program.block.len(),
            loops: program.loops.len(),
            lengths: Lengths {
                formatted: program.formatted.len(),
                untyped: program.untyped.len(),
                records: program.records.len(),
                slots: program.slots.len(),
                byte_reads: program.byte_reads.len(),
                scalar: program.scalar.len(),
                bounded: program.bounded.len(),
                range_checked: program.range_checked.len(),
                requires: program.requires.len(),
                built_formats: program.built_formats.len(),
                reordered: program.reordered.len(),
                appends: program.appends.len(),
                guarded: program.guarded.len(),
            },
            registers: self.registers.clone(),
            pending: self.pending.clone(),
            active: self.active,
            doubts: self.doubts.clone(),
            shared: self.shared.since(),
        }
    }

    pub(super) fn restore(&mut self, snapshot: Snapshot) {
        let kept = |id: &ValueId| (id.0 as usize) < snapshot.values;
        let (program, lengths) = (&mut self.program, snapshot.lengths);
        program.values.truncate(snapshot.values);
        program.block.truncate(snapshot.effects);
        program.loops.truncate(snapshot.loops);
        program.formatted.truncate(lengths.formatted);
        program.untyped.truncate(lengths.untyped);
        program.records.truncate(lengths.records);
        program.slots.truncate(lengths.slots);
        program.byte_reads.truncate(lengths.byte_reads);
        program.scalar.truncate(lengths.scalar);
        program.bounded.truncate(lengths.bounded);
        program.range_checked.truncate(lengths.range_checked);
        program.requires.truncate(lengths.requires);
        program.built_formats.truncate(lengths.built_formats);
        program.reordered.truncate(lengths.reordered);
        // A guarded read's lane bit is an id of the pass, and may be another value's after it.
        program.appends.truncate(lengths.appends);
        program.guarded.truncate(lengths.guarded);
        self.constants.retain(|_, id| kept(id));
        self.resources.retain(|_, id| kept(id));
        self.bits.retain(|_, id| kept(id));
        self.faces.retain(kept);
        self.exec_masked.retain(kept);
        for flag in &mut self.flags {
            *flag = flag.filter(kept);
        }
        self.registers = snapshot.registers;
        self.pending = snapshot.pending;
        self.active = snapshot.active;
        self.doubts = snapshot.doubts;
        self.shared.restore(snapshot.shared);
        let effects = snapshot.effects;
        self.shared.marks.retain(|mark| mark.effects < effects);
        let values = snapshot.values;
        let alive = |id: &ValueId| (id.0 as usize) < values;
        self.shared
            .exec_writes
            .retain(|select, exec| alive(select) && alive(exec));
    }
}
