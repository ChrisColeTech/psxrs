//! Every input of a PS4 module's compile. `docs/waves/BATCH.md` lists what a gfx7 module
//! depends on and why.

use shader::{
    FetchAttribute, FetchShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    UntypedFormat, WordPath,
};

use crate::constants::registers::PRIMITIVE_TYPE;
use crate::model::Registers;
use crate::services::kept::Shared;

/// The bits of a descriptor word that a module can depend on: a T#'s type, in its fourth
/// word. Every word keeps them, because any word may be a T#'s fourth. The others only say
/// what the draw binds, which each draw reads for itself.
pub(super) const SHAPE_BITS: u32 = 0xf000_0000;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) struct Key {
    pub vertex: bool,
    code: Shared<u8>,
    input_enable: u32,
    pub preserves_special_floats: bool,
    /// The device rounds each float operation alone (`Context::rounds_each_operation`).
    rounds_each_operation: bool,
    user_data: Vec<u32>,
    /// A fetch attribute's registers, components and index register, then its table's dword
    /// and its offset.
    fetch: Vec<([u8; 4], u32, u16)>,
    tables: Vec<(WordPath, Vec<u32>)>,
    assume_2d_images: bool,
    /// The untyped format loads' formats, from their V#s; none, and planning, at first.
    untyped: Vec<UntypedFormat>,
    untyped_planning: bool,
    /// Colour targets' channel orders, for a pixel program (`color_order.rs`).
    color_orders: [[u8; 4]; 8],
    /// The draw's primitive class, for a pixel program's ancillary input
    /// (`formats::primitive_class`).
    primitive_class: Option<u32>,
    /// Whether target 0 blends with a second source, the pixel program's MRT1 export.
    dual_source: bool,
    /// A gfx7 vertex program's instance step rates (`VGT_INSTANCE_STEP_RATE_0/1`).
    vertex_step_rates: [u32; 2],
    /// The numbers each image's texels hold, from its T# (a second pass, as the tables are).
    texel_numbers: Vec<(u32, shader::TexelNumber)>,
    /// The samplers that force sRGB decoding and the images that decode already, by binding
    /// (`stage_second::degamma`).
    degamma: Vec<u32>,
}

impl Key {
    /// The first compile, which finds where the program's image descriptors are.
    pub fn new(
        (vertex, code): (bool, &Shared<u8>),
        (input_enable, (preserves_special_floats, rounds_each_operation)): (u32, (bool, bool)),
        user_data: &[u32],
        fetch: Option<&FetchShader>,
    ) -> Self {
        let attributes = fetch.map_or(&[][..], |fetch| &fetch.attributes);
        let fields = |attribute: &FetchAttribute| {
            let FetchAttribute {
                register,
                components,
                table_register,
                table_dword,
                index_register,
                offset,
            } = *attribute;
            let bytes = [register, components, table_register, index_register];
            (bytes, table_dword, offset)
        };
        Self {
            vertex,
            code: code.clone(),
            input_enable,
            preserves_special_floats,
            rounds_each_operation,
            user_data: user_data.iter().map(|word| word & SHAPE_BITS).collect(),
            fetch: attributes.iter().map(fields).collect(),
            tables: Vec::new(),
            assume_2d_images: true,
            untyped: Vec::new(),
            untyped_planning: true,
            color_orders: [shader::COLOR_IN_ORDER; 8],
            primitive_class: None,
            dual_source: false,
            vertex_step_rates: [0; 2],
            texel_numbers: Vec::new(),
            degamma: Vec::new(),
        }
    }

    /// A pixel program's colour targets in their channel orders (`color_order.rs`).
    pub fn with_color_orders(mut self, orders: [[u8; 4]; 8]) -> Self {
        self.color_orders = orders;
        self
    }

    /// A gfx7 vertex program's step rates, from the draw's registers.
    pub fn with_step_rates(mut self, rates: [u32; 2]) -> Self {
        self.vertex_step_rates = rates;
        self
    }

    /// The numbers each image's texels hold, from its T# (`stage_second.rs`).
    pub fn with_texel_numbers(mut self, numbers: Vec<(u32, shader::TexelNumber)>) -> Self {
        self.texel_numbers = numbers;
        self
    }

    /// The texel numbers and the samplers whose samples the module decodes
    /// (`stage_second::numbered`).
    pub fn with_numbered(
        self,
        (numbers, degamma): (Vec<(u32, shader::TexelNumber)>, Vec<u32>),
    ) -> Self {
        Self {
            degamma,
            ..self.with_texel_numbers(numbers)
        }
    }

    /// A pixel program's draw rasterizes primitives of the class its registers say. A gfx7
    /// draw's target has one layer and one sample, so the rest of the ancillary input is 0.
    /// Its MRT1 export is target 0's second source when that target blends with one
    /// (reference-matched: shadPS4 `renderer_vulkan/vk_pipeline_cache.cpp:224-236`, the
    /// enabled equation's color factors and, when separate, its alpha ones).
    pub fn with_pixel(mut self, registers: &Registers) -> Self {
        let class = super::formats::primitive_class(registers.get(PRIMITIVE_TYPE));
        self.primitive_class = Some(class);
        let blend = crate::model::pipeline_state::blend(registers, 0);
        let (color, alpha) = (blend.color, blend.alpha);
        let factors = [color.0, color.2, alpha.0, alpha.2];
        self.dual_source = blend.enabled && factors.iter().any(|it| (15..=18).contains(it));
        self
    }

    /// The second compile, which is given each untyped load's format (`stages.rs`).
    pub fn with_untyped(mut self, formats: Vec<UntypedFormat>) -> Self {
        self.untyped = formats;
        self.untyped_planning = false;
        self
    }

    /// The second compile, which is given the image descriptors behind pointers.
    pub fn with_tables(mut self, mut tables: Vec<(WordPath, Vec<u32>)>) -> Self {
        for (_, words) in &mut tables {
            words.iter_mut().for_each(|word| *word &= SHAPE_BITS);
        }
        self.tables = tables;
        self.assume_2d_images = false;
        self
    }

    /// What is compiled: nothing that isn't in the key.
    pub fn binary(&self) -> ShaderBinary {
        let mut registers = ShaderRegisters::graphics(self.user_data.clone(), self.input_enable);
        registers.preserves_special_floats = Some(self.preserves_special_floats);
        registers.rounds_each_operation = self.rounds_each_operation;
        registers.assume_2d_images = self.assume_2d_images;
        registers.tables = self.tables.clone();
        registers.untyped_formats = self.untyped.clone();
        registers.untyped_planning = self.untyped_planning;
        registers.color_orders = self.color_orders;
        registers.vertex_step_rates = self.vertex_step_rates;
        registers.dual_source = self.dual_source;
        registers.texel_numbers = self.texel_numbers.clone();
        registers.degamma = self.degamma.clone();
        if let Some(class) = self.primitive_class {
            registers.primitive_class = Some(class);
            (registers.target_layers, registers.per_sample) = (Some(1), Some(false));
        }
        let attribute = |(bytes, table_dword, offset): &([u8; 4], u32, u16)| {
            let [register, components, table_register, index_register] = *bytes;
            FetchAttribute {
                register,
                components,
                table_register,
                table_dword: *table_dword,
                index_register,
                offset: *offset,
            }
        };
        registers.fetch = self.fetch.iter().map(attribute).collect();
        ShaderBinary {
            generation: Generation::Gfx7,
            stage: match self.vertex {
                true => ShaderStage::Vertex,
                false => ShaderStage::Pixel,
            },
            code: self.code.to_vec(),
            registers,
        }
    }
}
