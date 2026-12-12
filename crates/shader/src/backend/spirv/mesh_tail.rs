//! The end of a mesh program (`mesh.rs`): once every invocation has run the program, the
//! workgroup's counts give `OpSetMeshOutputsEXT`, and each invocation writes its staged vertex
//! and primitive at its own index when that is below the counts. The counts are what
//! `GS_ALLOC_REQ` sent (M0: primitives in bits 0-8, vertices in 12-20), at most the module's
//! limits; with no message they are 0. A primitive's word holds its vertices' indices in bits
//! 0-8, 10-18 and 20-28 and in bit 31 that it is culled (the ISA's `exp prim` layout).

use rspirv::spirv::{Op, SelectionControl, Word};

use super::{Emitter, backend_error};
use crate::constants::agc::{
    MESH_FIRST_WAVE_COUNTS, MESH_GROUP_FIELD, MESH_WAVE_INFO_SHIFT, MESH_WAVES_SHIFT,
};
use crate::model::{Error, ExportTarget, ShaderStage};

const VERTEX_COUNT_SHIFT: u32 = 12;
const INDEX_SHIFTS: [u32; 3] = [0, 10, 20];
const CULL_SHIFT: u32 = 31;

impl Emitter<'_> {
    fn word_op(&mut self, op: Op, operands: &[Word]) -> Result<Word, Error> {
        self.instruction(op, self.types.word, operands)
    }

    fn word_constant(&mut self, value: u32) -> Word {
        self.builder.constant_bit32(self.types.word, value)
    }

    /// The invocation's index in its workgroup (x; the workgroup is one row).
    fn invocation(&mut self) -> Result<Word, Error> {
        let variable = self
            .thread_id
            .ok_or_else(|| Error::Spirv("no LocalInvocationId".into()))?;
        let vector = (self
            .builder
            .load(self.types.word3, None, variable, None, []))
        .map_err(backend_error)?;
        (self
            .builder
            .composite_extract(self.types.word, None, vector, [0]))
        .map_err(backend_error)
    }

    /// s3 of a mesh program (`translate/mesh.rs`): the wave's number at bit 24, the waves at
    /// 28, and in the first wave its vertex and primitive.
    pub(super) fn mesh_wave_info(&mut self) -> Result<Word, Error> {
        let index = self.invocation()?;
        let lanes = self.binary.registers.wave_size;
        let waves = self.mesh_shape()?.threads / lanes;
        let size = self.word_constant(lanes);
        let wave = self.word_op(Op::UDiv, &[index, size])?;
        let shift = self.word_constant(MESH_WAVE_INFO_SHIFT);
        let number = self.word_op(Op::ShiftLeftLogical, &[wave, shift])?;
        let zero = self.word_constant(0);
        let boolean = self.builder.type_bool();
        let first = self.instruction(Op::IEqual, boolean, &[wave, zero])?;
        let counts = self.word_constant(MESH_FIRST_WAVE_COUNTS);
        let counts = self.instruction(Op::Select, self.types.word, &[first, counts, zero])?;
        let fixed = self.word_constant(waves << MESH_WAVES_SHIFT);
        let fields = self.word_op(Op::BitwiseOr, &[counts, fixed])?;
        self.word_op(Op::BitwiseOr, &[number, fields])
    }

    /// `field` of `word` from bit `shift`, at most `limit`.
    fn count(&mut self, word: Word, shift: u32, limit: u32) -> Result<Word, Error> {
        let shift = self.word_constant(shift);
        let moved = self.word_op(Op::ShiftRightLogical, &[word, shift])?;
        let mask = self.word_constant(MESH_GROUP_FIELD);
        let field = self.word_op(Op::BitwiseAnd, &[moved, mask])?;
        let limit = self.word_constant(limit);
        let boolean = self.builder.type_bool();
        let below = self.instruction(Op::ULessThan, boolean, &[field, limit])?;
        self.instruction(Op::Select, self.types.word, &[below, field, limit])
    }

    /// Runs `body` where `condition` holds.
    fn when(
        &mut self,
        condition: Word,
        body: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let (then, merge) = (self.builder.id(), self.builder.id());
        let builder = &mut self.builder;
        (builder.selection_merge(merge, SelectionControl::NONE)).map_err(backend_error)?;
        (builder.branch_conditional(condition, then, merge, [])).map_err(backend_error)?;
        builder.begin_block(Some(then)).map_err(backend_error)?;
        body(self)?;
        self.builder.branch(merge).map_err(backend_error)?;
        self.builder
            .begin_block(Some(merge))
            .map_err(backend_error)?;
        Ok(())
    }

    /// Element `index` of an output array, or of the first member of its blocks.
    fn element(&mut self, output: Word, pointee: Word, path: &[Word]) -> Result<Word, Error> {
        let class = rspirv::spirv::StorageClass::Output;
        let pointer = self.builder.type_pointer(None, class, pointee);
        (self
            .builder
            .access_chain(pointer, None, output, path.iter().copied()))
        .map_err(backend_error)
    }

    fn staged(
        &mut self,
        target: ExportTarget,
        ty: Word,
    ) -> Result<Option<(Word, Vec<Word>)>, Error> {
        let (Some(variable), Some(outputs)) = (
            self.outputs.get(&target).copied(),
            self.mesh_outputs.get(&target).cloned(),
        ) else {
            return Ok(None);
        };
        let value = (self.builder.load(ty, None, variable, None, [])).map_err(backend_error)?;
        Ok(Some((value, outputs)))
    }

    /// The vertex the invocation exported, at its index.
    fn write_vertex(&mut self, index: Word) -> Result<(), Error> {
        let (vec4, zero) = (self.types.vec4, self.word_constant(0));
        if let Some((position, outputs)) = self.staged(ExportTarget::Position(0), vec4)? {
            let pointer = self.element(outputs[0], vec4, &[index, zero])?;
            (self.builder.store(pointer, position, None, [])).map_err(backend_error)?;
        }
        let parameters: Vec<ExportTarget> = (self.mesh_outputs.keys())
            .filter(|it| matches!(it, ExportTarget::Parameter(_)))
            .copied()
            .collect();
        for target in parameters {
            if let Some((value, outputs)) = self.staged(target, vec4)? {
                let pointer = self.element(outputs[0], vec4, &[index])?;
                (self.builder.store(pointer, value, None, [])).map_err(backend_error)?;
            }
        }
        Ok(())
    }

    /// The primitive the invocation exported, at its index: its indices and its cull bit.
    fn write_primitive(&mut self, index: Word) -> Result<(), Error> {
        let word = self.types.word;
        let Some((packed, outputs)) = self.staged(ExportTarget::Primitive, word)? else {
            return Ok(());
        };
        let mut indices = Vec::with_capacity(INDEX_SHIFTS.len());
        for shift in INDEX_SHIFTS {
            indices.push(self.count(packed, shift, u32::MAX)?);
        }
        let word3 = self.builder.type_vector(word, 3);
        let vector =
            (self.builder.composite_construct(word3, None, indices)).map_err(backend_error)?;
        let pointer = self.element(outputs[0], word3, &[index])?;
        (self.builder.store(pointer, vector, None, [])).map_err(backend_error)?;
        let shift = self.word_constant(CULL_SHIFT);
        let bit = self.word_op(Op::ShiftRightLogical, &[packed, shift])?;
        let zero = self.word_constant(0);
        let boolean = self.builder.type_bool();
        let culled = self.instruction(Op::INotEqual, boolean, &[bit, zero])?;
        let pointer = self.element(outputs[1], boolean, &[index, zero])?;
        (self.builder.store(pointer, culled, None, [])).map_err(backend_error)
    }

    /// `Operation::End`: a mesh program's outputs (above), then the return.
    pub(super) fn end_program(&mut self) -> Result<(), Error> {
        if self.binary.stage == ShaderStage::Mesh {
            let shape = self.mesh_shape()?;
            self.group_barrier(false)?;
            let counts = match self.outputs.get(&ExportTarget::MeshCounts).copied() {
                Some(variable) => (self.builder.load(self.types.word, None, variable, None, []))
                    .map_err(backend_error)?,
                None => self.word_constant(0),
            };
            let primitives = self.count(counts, 0, shape.max_primitives)?;
            let vertices = self.count(counts, VERTEX_COUNT_SHIFT, shape.max_vertices)?;
            (self.builder.set_mesh_outputs_ext(vertices, primitives)).map_err(backend_error)?;
            let index = self.invocation()?;
            let boolean = self.builder.type_bool();
            let vertex = self.instruction(Op::ULessThan, boolean, &[index, vertices])?;
            self.when(vertex, |this| this.write_vertex(index))?;
            let primitive = self.instruction(Op::ULessThan, boolean, &[index, primitives])?;
            self.when(primitive, |this| this.write_primitive(index))?;
        }
        self.copy_last_state()?; // a cut's first half (`group_memory.rs`)
        self.builder.ret().map_err(backend_error)
    }
}
