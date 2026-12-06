//! A mesh program's interface (`ShaderStage::Mesh`, SPV_EXT_mesh_shader, SPIR-V 1.4).
//!
//! **Staging.** A mesh shader may write its outputs only after `OpSetMeshOutputsEXT`, which
//! every invocation runs once, in uniform control flow, with the counts. The console's program
//! sends the counts (`GS_ALLOC_REQ`) from one wave and exports from every lane, in any order.
//! So each export goes to a variable of the invocation's own (`Private`), the counts to one of
//! the workgroup's, and the program's end (`mesh_tail.rs`) writes them out: after a group
//! barrier, the counts, then each invocation's vertex and primitive at its own index.
//!
//! **Outputs.** Per vertex: `Position` in a block (`gl_MeshVerticesEXT`), each parameter at its
//! location; per primitive: `PrimitiveTriangleIndicesEXT` and `CullPrimitiveEXT` in a block.

use rspirv::dr::Operand;
use rspirv::spirv::{BuiltIn, Decoration, StorageClass, Word};

use super::Emitter;
use crate::model::{Error, ExportTarget, MeshShape};

/// SPIR-V 1.4, which SPV_EXT_mesh_shader needs.
pub(super) const MESH_SPIRV_MINOR: u8 = 4;

impl Emitter<'_> {
    pub(super) fn mesh_shape(&self) -> Result<MeshShape, Error> {
        let shape = self.binary.registers.mesh;
        shape.ok_or_else(|| Error::Spirv("a mesh program without its MeshShape".into()))
    }

    fn array(&mut self, element: Word, length: u32) -> Word {
        let length = self.builder.constant_bit32(self.types.word, length);
        self.builder.type_array(element, length)
    }

    fn global(&mut self, class: StorageClass, ty: Word, initializer: Option<Word>) -> Word {
        let pointer = self.builder.type_pointer(None, class, ty);
        self.builder.variable(pointer, None, class, initializer)
    }

    /// An output array of a block of one built-in member, per vertex or per primitive.
    fn built_in_block(
        &mut self,
        member: Word,
        built_in: BuiltIn,
        length: u32,
        per_primitive: bool,
    ) -> Word {
        // A struct of its own: the decorations are this block's.
        let id = self.builder.id();
        let block = self.builder.type_struct_id(Some(id), [member]);
        self.builder.decorate(block, Decoration::Block, []);
        let decoration = [Operand::BuiltIn(built_in)];
        self.builder
            .member_decorate(block, 0, Decoration::BuiltIn, decoration);
        if per_primitive {
            self.builder
                .member_decorate(block, 0, Decoration::PerPrimitiveEXT, []);
        }
        let array = self.array(block, length);
        self.global(StorageClass::Output, array, None)
    }

    /// The staging variable of a mesh export, and the output it is written to at the end.
    pub(super) fn mesh_output(&mut self, target: ExportTarget) -> Result<Word, Error> {
        let shape = self.mesh_shape()?;
        let (word, vec4) = (self.types.word, self.types.vec4);
        let (staged, output) = match target {
            ExportTarget::Position(0) => {
                let output =
                    self.built_in_block(vec4, BuiltIn::Position, shape.max_vertices, false);
                (vec4, vec![output])
            }
            ExportTarget::Parameter(location) => {
                let array = self.array(vec4, shape.max_vertices);
                let output = self.global(StorageClass::Output, array, None);
                let operand = [Operand::LiteralBit32(u32::from(location))];
                self.builder.decorate(output, Decoration::Location, operand);
                (vec4, vec![output])
            }
            ExportTarget::Primitive => {
                let indices = self.builder.type_vector(word, 3);
                let array = self.array(indices, shape.max_primitives);
                let output = self.global(StorageClass::Output, array, None);
                let decoration = [Operand::BuiltIn(BuiltIn::PrimitiveTriangleIndicesEXT)];
                self.builder
                    .decorate(output, Decoration::BuiltIn, decoration);
                let boolean = self.builder.type_bool();
                let cull = BuiltIn::CullPrimitiveEXT;
                let culled = self.built_in_block(boolean, cull, shape.max_primitives, true);
                (word, vec![output, culled])
            }
            ExportTarget::MeshCounts => {
                let counts = self.global(StorageClass::Workgroup, word, None);
                self.mesh_outputs.insert(target, Vec::new());
                return Ok(counts);
            }
            other => {
                return Err(Error::Spirv(format!(
                    "export {other:?} from a mesh program"
                )));
            }
        };
        let zero = self.builder.constant_null(staged);
        let variable = self.global(StorageClass::Private, staged, Some(zero));
        self.mesh_outputs.insert(target, output);
        Ok(variable)
    }

    /// The entry point's interface: SPIR-V 1.4 lists every global variable the entry point
    /// uses; before it, only the inputs and outputs.
    pub(super) fn entry_interface(&mut self) -> Vec<Word> {
        let listed = std::mem::take(&mut self.interface);
        if self.mesh_shape().is_err() {
            return listed;
        }
        let module = self.builder.module_ref();
        let globals = module.types_global_values.iter();
        let variables = globals.filter(|it| it.class.opcode == rspirv::spirv::Op::Variable);
        variables.filter_map(|it| it.result_id).collect()
    }
}
