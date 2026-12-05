use super::gfx10::WaveSize;

/// The stages this reader knows. A vertex program is a geometry-stage program on gfx10.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgcStage {
    Compute,
    Pixel,
    Geometry,
}

/// A register's dword index in its space, and the value the program needs there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AgcRegister {
    pub index: u32,
    pub value: u32,
}

/// An input or output semantic, as stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AgcSemantic(pub u32);

impl AgcSemantic {
    pub fn id(self) -> u8 {
        self.0.to_le_bytes()[0]
    }

    /// The register or parameter that carries it.
    pub fn hardware_mapping(self) -> u8 {
        self.0.to_le_bytes()[1]
    }

    pub fn elements(self) -> u8 {
        self.0.to_le_bytes()[2] & 0xf
    }
}

/// Registers outside the two tables, and what a draw or dispatch must set up.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AgcSpecials {
    pub geometry_control: AgcRegister,
    pub stages_enable: AgcRegister,
    pub dispatch_modifier: u32,
    /// The first and last user-data register, as stored.
    pub user_data_range: [u16; 2],
    pub draw_modifier: u64,
    pub output_primitive: AgcRegister,
    pub user_vgprs: AgcRegister,
}

/// The AGC shader object that describes a program.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgcShader {
    pub stage: AgcStage,
    pub wave: WaveSize,
    /// The bytes from the first instruction to the end of the footer.
    pub shader_bytes: usize,
    pub context: Vec<AgcRegister>,
    pub shader: Vec<AgcRegister>,
    pub specials: AgcSpecials,
    pub inputs: Vec<AgcSemantic>,
    pub outputs: Vec<AgcSemantic>,
}

/// A program read from a file: its description, and exactly its code.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgcProgram {
    /// Where the shader object is in the file.
    pub object_offset: usize,
    /// Where the first instruction is in the file. When an executable holds identical copies
    /// of a program, this is the first.
    pub code_offset: usize,
    pub shader: AgcShader,
    /// The instructions, up to the length the footer states. That includes any `s_code_end`
    /// padding after the last `s_endpgm`, and not the debug block.
    pub code: Vec<u8>,
    pub hash: u32,
}

/// What an executable or archive holds.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AgcPrograms {
    pub programs: Vec<AgcProgram>,
    /// Objects of a stage this reader doesn't read, by offset and stage number: the halves of
    /// fused shaders (4, 6 and 8 in GTA VI), which a title fuses when it runs.
    pub unread: Vec<(usize, u8)>,
    /// Footers no program has. Only an unread object's footer may be left: there are never
    /// more of these than unread objects.
    pub unmatched_footers: usize,
}

/// The two programs of one effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgcEffect {
    pub vertex: AgcProgram,
    pub pixel: AgcProgram,
}
