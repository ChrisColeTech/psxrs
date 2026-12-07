//! What the register file keeps for the wave's view of scalars and branches
//! (`wave_words.rs`, `vcc_branches.rs`).

use std::collections::HashSet;

use crate::model::ValueId;

/// The kept selects, and the values already shown to be the wave's for a reader's predicate.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::translate) struct WaveWords {
    pub joins: HashSet<ValueId>,
    pub checked: HashSet<(ValueId, ValueId)>,
    /// The loop variables that stand for scalar registers (`carry.rs` `open`).
    pub scalars: HashSet<ValueId>,
    /// The VCC bits `s_cbranch_vccz`/`vccnz` took their way by, shown the same in every lane
    /// on (`vcc_branches.rs`).
    pub vcc_branches: Vec<ValueId>,
    /// Each value EXEC was given, written and as the register held it, with the block
    /// predicate of its write (`vcc_branches.rs`).
    pub exec_writes: Vec<(ValueId, ValueId)>,
    /// The EXEC bits `s_cbranch_execz`/`execnz` tested, in program order.
    pub execz_tested: Vec<ValueId>,
}
