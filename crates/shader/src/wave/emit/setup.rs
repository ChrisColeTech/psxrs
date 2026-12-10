//! The module's header and interface: capabilities, types, the subgroup and workgroup
//! built-ins, the storage buffers (the dispatch's words, the page table, the status words,
//! the GDS) and the workgroup arrays (the LDS, the exchange words, the waves' states).

use rspirv::dr::{Builder, Operand};
use rspirv::spirv::{
    AddressingModel, BuiltIn, Capability, Decoration, MemoryModel, StorageClass, Word,
};

use super::Emitter;
use crate::constants::wave::{
    EXCHANGE_WORDS, GDS_BINDING, MAP_BINDING, PARAMS_BINDING, SGPRS, STATUS_BINDING,
};
use crate::constants::{PHYSICAL_STORAGE_EXTENSION, SPIRV_MAJOR, SPIRV_MINOR};
use crate::model::Error;

#[derive(Clone, Copy, Default)]
pub(in crate::wave) struct Types {
    pub void: Word,
    pub u32: Word,
    pub i32: Word,
    pub u64: Word,
    pub f32: Word,
    pub bool: Word,
    pub uvec2: Word,
    pub uvec3: Word,
    pub uvec4: Word,
    pub function_u32: Word,
    pub storage_u32: Word,
    pub shared_u32: Word,
    pub physical_u32: Word,
    pub input_u32: Word,
    pub input_uvec3: Word,
}

#[derive(Clone, Copy, Default)]
pub(in crate::wave) struct Io {
    pub subgroup: Word,
    pub invocation: Word,
    pub group: Word,
    pub params: Word,
    pub map: Word,
    pub status: Word,
    pub gds: Option<Word>,
    pub lds: Option<Word>,
    pub exchange: Word,
    pub states: Word,
    /// Per wave: the stores its low half has made (`order.rs`).
    pub order: Word,
    /// Per half of each wave: its SGPRs, when the group's workgroup memory has room.
    pub sgprs: Option<Word>,
}

/// The most workgroup memory a module uses with its SGPRs in it: the least
/// `maxComputeSharedMemorySize` of the devices the wave model runs on (MoltenVK's 32 KiB).
const SGPR_SHARED_BYTES: u32 = 32 << 10;

/// The types and the GLSL.std.450 import, with the module's header.
pub(super) fn types(b: &mut Builder) -> (Types, Word) {
    b.set_version(SPIRV_MAJOR, SPIRV_MINOR);
    for capability in [
        Capability::Shader,
        Capability::GroupNonUniform,
        Capability::GroupNonUniformBallot,
        Capability::GroupNonUniformShuffle,
        Capability::PhysicalStorageBufferAddresses,
        // Software binary64 over u64 words (`binary64.rs`): the device has no float64.
        Capability::Int64,
    ] {
        b.capability(capability);
    }
    b.extension(PHYSICAL_STORAGE_EXTENSION);
    let glsl = b.ext_inst_import("GLSL.std.450");
    b.memory_model(
        AddressingModel::PhysicalStorageBuffer64,
        MemoryModel::GLSL450,
    );
    let u32 = b.type_int(32, 0);
    let f32 = b.type_float(32);
    let uvec3 = b.type_vector(u32, 3);
    let types = Types {
        void: b.type_void(),
        u32,
        i32: b.type_int(32, 1),
        u64: b.type_int(64, 0),
        f32,
        bool: b.type_bool(),
        uvec2: b.type_vector(u32, 2),
        uvec3,
        uvec4: b.type_vector(u32, 4),
        function_u32: b.type_pointer(None, StorageClass::Function, u32),
        storage_u32: b.type_pointer(None, StorageClass::StorageBuffer, u32),
        shared_u32: b.type_pointer(None, StorageClass::Workgroup, u32),
        physical_u32: b.type_pointer(None, StorageClass::PhysicalStorageBuffer, u32),
        input_u32: b.type_pointer(None, StorageClass::Input, u32),
        input_uvec3: b.type_pointer(None, StorageClass::Input, uvec3),
    };
    (types, glsl)
}

impl Emitter<'_> {
    fn built_in(&mut self, pointer: Word, which: BuiltIn) -> Word {
        let variable = self.b.variable(pointer, None, StorageClass::Input, None);
        let operand = [Operand::BuiltIn(which)];
        self.b.decorate(variable, Decoration::BuiltIn, operand);
        variable
    }

    /// The one block type every buffer has: a runtime array of words.
    fn block_pointer(&mut self) -> Word {
        let b = &mut self.b;
        let words = b.type_runtime_array(self.ty.u32);
        b.decorate(words, Decoration::ArrayStride, [Operand::LiteralBit32(4)]);
        let block = b.type_struct([words]);
        b.decorate(block, Decoration::Block, []);
        b.member_decorate(block, 0, Decoration::Offset, [Operand::LiteralBit32(0)]);
        b.type_pointer(None, StorageClass::StorageBuffer, block)
    }

    fn storage_buffer(&mut self, pointer: Word, binding: u32) -> Word {
        let b = &mut self.b;
        let variable = b.variable(pointer, None, StorageClass::StorageBuffer, None);
        b.decorate(
            variable,
            Decoration::DescriptorSet,
            [Operand::LiteralBit32(0)],
        );
        b.decorate(
            variable,
            Decoration::Binding,
            [Operand::LiteralBit32(binding)],
        );
        variable
    }

    fn shared(&mut self, words: u32) -> Word {
        let length = self.u(words);
        let array = self.b.type_array(self.ty.u32, length);
        let pointer = self.b.type_pointer(None, StorageClass::Workgroup, array);
        self.b
            .variable(pointer, None, StorageClass::Workgroup, None)
    }

    /// Declares the interface; answers the workgroup bytes it uses.
    pub(super) fn declare(&mut self, uses_gds: bool) -> Result<u32, Error> {
        let (input_u32, input_uvec3) = (self.ty.input_u32, self.ty.input_uvec3);
        self.io.subgroup = self.built_in(input_u32, BuiltIn::SubgroupId);
        self.io.invocation = self.built_in(input_u32, BuiltIn::SubgroupLocalInvocationId);
        self.io.group = self.built_in(input_uvec3, BuiltIn::WorkgroupId);
        let block = self.block_pointer();
        self.io.params = self.storage_buffer(block, PARAMS_BINDING);
        self.io.map = self.storage_buffer(block, MAP_BINDING);
        self.io.status = self.storage_buffer(block, STATUS_BINDING);
        if uses_gds {
            self.io.gds = Some(self.storage_buffer(block, GDS_BINDING));
        }
        let waves = self.entry.waves();
        let lds_words = self.entry.lds_bytes / 4;
        if lds_words > 0 {
            self.io.lds = Some(self.shared(lds_words));
        }
        let exchange_words = 2 * waves * EXCHANGE_WORDS;
        self.io.exchange = self.shared(exchange_words);
        self.io.states = self.shared(2 * waves);
        self.io.order = self.shared(waves);
        let words = lds_words + exchange_words + 3 * waves;
        // Each half's SGPRs (`skeleton.rs`), when they fit beside the rest: else they stay
        // each invocation's own.
        let sgpr_words = 2 * waves * SGPRS;
        if 4 * (words + sgpr_words) > SGPR_SHARED_BYTES {
            return Ok(4 * words);
        }
        self.io.sgprs = Some(self.shared(sgpr_words));
        Ok(4 * (words + sgpr_words))
    }

    /// A pointer to word `index` of a storage buffer variable.
    pub fn storage_word(&mut self, buffer: Word, index: Word) -> Result<Word, Error> {
        let zero = self.u(0);
        let ty = self.ty.storage_u32;
        self.op(rspirv::spirv::Op::AccessChain, ty, &[buffer, zero, index])
    }

    /// A pointer to word `index` of a workgroup array.
    pub fn shared_word(&mut self, array: Word, index: Word) -> Result<Word, Error> {
        let ty = self.ty.shared_u32;
        self.op(rspirv::spirv::Op::AccessChain, ty, &[array, index])
    }
}
