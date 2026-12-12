//! A pipeline with the layouts its draws' sets are made with, kept between draws.

use std::sync::Arc;

use ash::vk;

use super::key_parts::Bindings;
use super::pipeline_key::PipelineKey;
use crate::constants::SPIRV_MAGIC;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};

type Stages = vk::ShaderStageFlags;
/// SPIR-V: the header's words, `OpCapability` (two words), and `FragmentBarycentricKHR`.
const HEADER_WORDS: usize = 5;
const CAPABILITY: u32 = 2 << 16 | 17;
const FRAGMENT_BARYCENTRIC: u32 = 5284;
const RUNTIME_DESCRIPTOR_ARRAY: u32 = 5302;
/// `OpVariable` and its storage-class operand, private (6): a draw's LDS array.
const OP_VARIABLE: u32 = 59;
const STORAGE_PRIVATE: u32 = 6;

/// Whether a module declares a `Private` variable, which a draw's LDS array is.
fn declares_private(spirv: &[u32]) -> bool {
    let mut at = HEADER_WORDS;
    while let Some(&first) = spirv.get(at) {
        let words = (first >> 16) as usize;
        if words == 0 {
            return false;
        }
        if first & 0xffff == OP_VARIABLE && spirv.get(at + 3) == Some(&STORAGE_PRIVATE) {
            return true;
        }
        at += words;
    }
    false
}

/// Whether a module declares a capability: the capabilities come first after the header.
fn declares(spirv: &[u32], capability: u32) -> bool {
    let words = spirv.get(HEADER_WORDS..).unwrap_or_default();
    let pairs = words.as_chunks::<2>().0.iter();
    let mut declared = pairs.take_while(|[opcode, _]| *opcode == CAPABILITY);
    declared.any(|[_, found]| *found == capability)
}

pub(super) struct Pipeline {
    context: Arc<Context>,
    /// The vertex stage's, then the pixel stage's when it has one, then the kept tables'.
    pub set_layouts: Vec<vk::DescriptorSetLayout>,
    /// How many of them are the stages', which each draw allocates but the pushed one.
    pub stage_sets: usize,
    /// The stage set pushed rather than allocated, the last (`push_sets.rs`).
    pub pushed: Option<usize>,
    pub layout: vk::PipelineLayout,
    pub pipeline: vk::Pipeline,
    /// Only while the pipeline is made.
    modules: Vec<vk::ShaderModule>,
}

impl Pipeline {
    pub fn create(context: &Arc<Context>, key: &PipelineKey) -> Result<Self, Error> {
        if key.mesh && context.supported.mesh.is_none() {
            let what = "a fast-launch (mesh) draw, without VK_EXT_mesh_shader";
            return Err(Error::Unsupported(what.to_owned()));
        }
        let mut created = Self {
            context: Arc::clone(context),
            set_layouts: Vec::new(),
            stage_sets: 0,
            pushed: None,
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            modules: Vec::new(),
        };
        let pixel = vk::ShaderStageFlags::FRAGMENT;
        let vertex = match key.mesh {
            true => vk::ShaderStageFlags::MESH_EXT,
            false => vk::ShaderStageFlags::VERTEX,
        };
        let pushed = super::push_sets::last_pushed(context, key);
        created.add_set(&key.vertex.1, vertex, pushed && key.pixel.is_none())?;
        if let Some((_, bindings)) = &key.pixel {
            created.add_set(bindings, pixel, pushed)?;
        }
        created.pushed = pushed.then(|| created.set_layouts.len() - 1);
        // Each kept table's set after the stages' (`tables.rs`), its variable moved there.
        created.stage_sets = created.set_layouts.len();
        let first = created.set_layouts.len() as u32;
        let mut moves: [Vec<(u32, u32)>; 2] = [Vec::new(), Vec::new()];
        for (slot, (stage, binding, kind, count)) in (first..).zip(&key.tables) {
            let made = super::tables::table_set::layout(context, *kind, *count)?;
            created.set_layouts.push(made);
            moves[usize::from(*stage).min(1)].push((*binding, slot));
        }
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&created.set_layouts);
        // SAFETY: the set layouts are live and belong to this device.
        created.layout = unsafe { context.device.create_pipeline_layout(&info, None) }
            .map_err(|error| vk_error("pipeline-layout creation", error))?;
        let moved = super::tables::table_spirv::moved;
        let vertex_words = moved(&key.vertex.0, &moves[0])?;
        let pixel_words = (key.pixel.as_ref()).map(|(words, _)| moved(words, &moves[1]));
        let pixel_words = pixel_words.transpose()?;
        let mut stages = Vec::new();
        for (flag, spirv, name) in [
            (vertex, Some(&vertex_words[..]), "vertex or mesh"),
            (
                vk::ShaderStageFlags::GEOMETRY,
                key.geometry.as_deref(),
                "rectangle",
            ),
            (pixel, pixel_words.as_deref(), "pixel"),
        ] {
            if let Some(spirv) = spirv {
                stages.push((flag, created.module(spirv, name)?));
            }
        }
        created.pipeline = super::pipeline::create(context, key, created.layout, &stages)?;
        created.release_modules();
        Ok(created)
    }

    /// Adds a stage's set's layout; `pushed`, for a push (`push_sets.rs`).
    fn add_set(&mut self, bindings: &Bindings, flags: Stages, pushed: bool) -> Result<(), Error> {
        let binding = |(number, kind, count): &(u32, vk::DescriptorType, u32)| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(*number)
                .descriptor_type(*kind)
                .descriptor_count(*count)
                .stage_flags(flags)
        };
        let bindings: Vec<_> = bindings.iter().map(binding).collect();
        let pushed = super::push_sets::layout_flags(pushed);
        let info = (vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings)).flags(pushed);
        // SAFETY: info points at the live bindings; the layout is released in Drop.
        let layout = unsafe {
            self.context
                .device
                .create_descriptor_set_layout(&info, None)
        }
        .map_err(|error| vk_error("descriptor-set layout creation", error))?;
        self.set_layouts.push(layout);
        Ok(())
    }

    fn module(&mut self, spirv: &[u32], stage: &'static str) -> Result<vk::ShaderModule, Error> {
        if spirv.first().copied() != Some(SPIRV_MAGIC) {
            return Err(Error::Shader(format!("{stage} module has no SPIR-V magic")));
        }
        if !self.context.supported.barycentric && declares(spirv, FRAGMENT_BARYCENTRIC) {
            let what = "a pixel module reading each vertex's words (16-bit interpolation), \
                        without VK_KHR_fragment_shader_barycentric";
            return Err(Error::Unsupported(what.to_owned()));
        }
        if !self.context.supported.image_tables && declares(spirv, RUNTIME_DESCRIPTOR_ARRAY) {
            let what = "a module indexing a bindless table of T#s per lane, without \
                        Supported::image_tables";
            return Err(Error::Unsupported(what.to_owned()));
        }
        // A draw's LDS is one `Private` array per invocation, sized from the device's 32-lane
        // subgroup (`translate/draw_shared.rs`); another subgroup size would index past it.
        if stage == "pixel" && declares_private(spirv) && !self.context.supported.subgroups_of_32 {
            let what = "a pixel module keeping per-invocation shared memory, without subgroups \
                        of 32 invocations";
            return Err(Error::Unsupported(what.to_owned()));
        }
        let spirv = super::super::wave_swap::swapped(spirv);
        let info = vk::ShaderModuleCreateInfo::default().code(&spirv);
        // SAFETY: the words are aligned and live through the call; released below or in Drop.
        let module = unsafe { self.context.device.create_shader_module(&info, None) }
            .map_err(|error| vk_error("shader-module creation", error))?;
        self.modules.push(module);
        Ok(module)
    }

    fn release_modules(&mut self) {
        for module in self.modules.drain(..) {
            // SAFETY: the module is owned here, and no pipeline is being made with it.
            unsafe { self.context.device.destroy_shader_module(module, None) };
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.release_modules();
        let device = &self.context.device;
        // SAFETY: the handles are owned here or null. Each draw shares the pipeline until the
        // device has finished it, so nothing uses them now.
        unsafe {
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_pipeline_layout(self.layout, None);
            for layout in &self.set_layouts {
                device.destroy_descriptor_set_layout(*layout, None);
            }
        }
    }
}
