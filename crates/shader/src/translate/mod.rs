mod access;
mod ancillary;
mod buffer_atomic;
mod buffer_stores;
mod buffers;
mod built;
mod carry;
mod compare;
mod control_graph;
mod copies;
mod coverage;
mod cube;
mod descriptors;
mod doubt_bits;
mod doubt_flow;
mod doubt_truth;
mod doubts;
mod dpp;
mod dpp_write;
mod export;
mod flow;
mod gds;
mod gfx10;
mod half;
mod image_address;
mod image_forms;
mod image_info;
mod images;
mod interpolate;
mod iterate;
mod kept_words;
mod loop_implies;
mod loops;
mod masks;
mod median;
mod mesh;
mod mesh_output;
mod order;
mod predicate_selects;
mod predicates;
mod quad;
mod quiet_shared;
mod registers;
mod scalar;
mod scalar_carry;
mod scalar_masks;
mod scalar_tables;
mod sdwa;
mod shared;
mod shared_loops;
mod shared_state;
mod start;
mod truth_table;
mod typed;
mod unwritten_memory;
mod vcc_word;
mod vector;
mod vector_carry;
mod vector_composite;
mod vector_tables;
mod vector_wide;
mod vertex_input;
mod waterfall;
mod waterfall_shapes;
mod wave;

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::constants::{DWORD_BYTES, FIELD_OPCODE, SOPP_BRANCHES, opcodes::sopp};
use crate::model::{
    Class, Control, Error, Generation, Instruction, Operation, Program, ShaderBinary, ValueId,
    ValueKind, ValueType,
};

pub(crate) use coverage::has_translation;
use iterate::Frame;
use loops::LoopPlan;
pub(crate) use loops::plan as loop_plan;
use registers::Registers;
pub(crate) use start::translate;

/// Turns decoded instructions into IR, tracking which value every register holds.
pub(crate) struct Translator<'a> {
    pub program: Program,
    binary: &'a ShaderBinary,
    registers: Registers,
    constants: HashMap<u32, ValueId>,
    resources: HashMap<ValueKind, ValueId>,
    /// The two lane-bit constants, made on first use.
    flags: [Option<ValueId>; 2],
    /// The lane bits computed so far, by their computation.
    bits: HashMap<ValueKind, ValueId>,
    /// The predicate under which the instruction being translated runs.
    active: ValueId,
    /// EXEC (a lane is on) as the last untaken `s_cbranch_execz` saw it, no join or loop since.
    not_empty: Option<ValueId>,
    image_paths: HashMap<usize, crate::model::WordPath>, // By control flow (`descriptors.rs`).
    /// Branch edges on their way to a target offset.
    pending: BTreeMap<usize, Vec<ValueId>>,
    /// The cube face numbers computed so far (`v_cubeid_f32` results).
    faces: HashSet<ValueId>,
    plan: LoopPlan,
    /// The loops whose bodies are being translated, outermost first.
    frames: Vec<Frame>,
    /// The first effect since the last start or end of a loop (`order.rs`).
    stretch: usize,
    doubts: doubts::Doubts,
    shared: shared::Shared,
}

impl Translator<'_> {
    fn instruction(&mut self, instruction: &Instruction, last: bool) -> Result<(), Error> {
        let (class, opcode) = (instruction.class, instruction.opcode);
        if (class, opcode) == (Class::Sopp, sopp::S_ENDPGM) {
            if last {
                self.program.block.push(Operation::End);
                return Ok(());
            }
            return self.stop();
        }
        // Code no lane can reach is not translated: it has no effect and may read registers
        // nothing wrote.
        if !self.reachable() {
            return Ok(());
        }
        if let Control::Sdwa(sdwa) = instruction.control {
            return self.sdwa(instruction, sdwa);
        }
        if let Control::Dpp(dpp) = instruction.control {
            return self.dpp(instruction, dpp);
        }
        self.operation(instruction)
    }

    /// One instruction's operation, by its class.
    fn operation(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let (class, opcode) = (instruction.class, instruction.opcode);
        match class {
            // Waits, no-ops and trace markers do nothing a single lane can observe.
            Class::Sopp if [sopp::S_NOP, sopp::S_WAITCNT, sopp::S_TTRACEDATA].contains(&opcode) => {
                Ok(())
            }
            Class::Sopp if SOPP_BRANCHES.contains(&opcode) => self.branch(instruction),
            Class::Sopp if shared::SIGNALS.contains(&opcode) => self.signal(instruction),
            Class::Sop2 if self.added_empty(instruction)? => Ok(()),
            Class::Sop1 | Class::Sop2 | Class::Sopk | Class::Sopc => self.scalar(instruction),
            Class::Smrd => self.scalar_memory(instruction),
            Class::Vop => self.vector(instruction),
            Class::Vintrp => self.interpolate(instruction),
            Class::Mubuf | Class::Mtbuf => self.buffer_like(instruction),
            Class::Mimg => self.image(instruction),
            Class::Exp => self.export(instruction),
            Class::Ds => self.data_share(instruction),
            Class::Gfx10 => self.gfx10(instruction),
            _ => Err(self.untranslated(instruction)),
        }
    }

    pub(super) fn error(
        &self,
        instruction: &Instruction,
        field: &'static str,
        reason: impl std::fmt::Display,
    ) -> Error {
        let generation = self.binary.generation;
        let mut text = format!("{}: {reason}", instruction.mnemonic());
        // gfx10's listings count words, and so do its decoder's refusals.
        if generation == Generation::Gfx10 {
            text += &format!(" (word 0x{:x})", instruction.offset / DWORD_BYTES);
        }
        Error::decode(generation, instruction.offset, field, text)
    }

    pub(super) fn untranslated(&self, instruction: &Instruction) -> Error {
        self.error(instruction, FIELD_OPCODE, "no translation for this opcode")
    }

    pub(super) fn word(&mut self, kind: ValueKind) -> Result<ValueId, Error> {
        self.program.add_value(ValueType::U32, kind)
    }

    pub(super) fn constant(&mut self, value: u32) -> Result<ValueId, Error> {
        if let Some(id) = self.constants.get(&value) {
            return Ok(*id);
        }
        let id = self.word(ValueKind::Constant(value))?;
        self.constants.insert(value, id);
        Ok(id)
    }

    /// One IR value per distinct resource, however many instructions use it.
    pub(super) fn resource(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        if let Some(id) = self.resources.get(&kind) {
            return Ok(*id);
        }
        let id = self.program.add_value(ty, kind.clone())?;
        self.resources.insert(kind, id);
        Ok(id)
    }
}
