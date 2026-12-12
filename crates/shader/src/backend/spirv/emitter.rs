//! A new emitter for one module: its builder and types, the program, and the form it is
//! emitted in (whole, or one half of a cut, `group_memory.rs`).

use std::collections::HashMap;

use rspirv::dr::Builder;

use super::group_memory::CutHalf;
use super::{Emitter, Types};
use crate::model::{Program, ShaderBinary};
use crate::passes::Analysis;

impl<'a> Emitter<'a> {
    pub(super) fn new(
        (builder, types): (Builder, Types),
        (program, analysis, binary): (&'a Program, &'a Analysis, &'a ShaderBinary),
        (live, half): (&'a [bool], Option<CutHalf<'a>>),
    ) -> Self {
        Emitter {
            builder,
            types,
            program,
            analysis,
            binary,
            live,
            half,
            group_buffer: None,
            carried_out: vec![false; half.map_or(0, |it| it.2.len())],
            ids: vec![None; program.values.len()],
            floats: HashMap::new(),
            interface: Vec::new(),
            thread_id: None,
            group_id: None,
            global_id: None,
            vertex_index: None,
            attributes: HashMap::new(),
            outputs: HashMap::new(),
            mesh_outputs: HashMap::new(),
            buffer_types: None,
            words: None,
            fragment_position: None,
            instance_index: None,
            subgroup_lane: None,
            layer: None,
            front_face: None,
            vertex_words: HashMap::new(),
            barycentrics: HashMap::new(),
            vertex_inputs: HashMap::new(),
            glsl: None,
            lengths: HashMap::new(),
            carried: HashMap::new(),
            shared: None,
            gds: None,
            guest_map: None,
        }
    }
}
