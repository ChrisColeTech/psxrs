//! Runs a wave-model module (`shader::compile_wave`): its pipeline kept per module, its user
//! words and an empty status bound with the page table of the guest's memory
//! (`wave_memory.rs`) and the GDS, one dispatch waited for. The module reads and writes guest
//! memory itself, so nothing is copied back; a flag the module set in the status words is
//! refused by name with the address it names.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::sections::GuestSections;
use shader::wave_layout::{
    FLAG_FORMAT, FLAG_SWIZZLED, FLAG_UNMAPPED, GDS_BINDING, MAP_BINDING, PARAM_USER_WORDS,
    PARAMS_BINDING, STATUS_ADDRESS, STATUS_BINDING, STATUS_FLAGS, STATUS_WORDS,
};

use super::compute_objects::Objects;
use super::context::Context;
use super::resources::{Commands, HostBuffer};
use super::wave_memory::WaveMemory;
use crate::model::Error;

/// One dispatch of a wave-model module.
pub(crate) struct WaveDispatch<'a> {
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub spirv: &'a [u32],
    pub invocations: u32,
    pub shared_bytes: u32,
    pub user: &'a [u32],
    pub groups: [u32; 3],
    /// The GDS's buffer, for a module that uses it.
    pub gds: Option<vk::Buffer>,
}

pub(crate) struct WaveRunner {
    context: Arc<Context>,
    commands: Commands,
    memory: WaveMemory,
    pipelines: HashMap<u64, Objects>,
    params: HostBuffer,
    status: HostBuffer,
}

const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;

impl WaveRunner {
    /// Refused by name on a device whose subgroups aren't 32 invocations with ballots and
    /// shuffles, or that can't read guest memory by address.
    pub fn create(context: Arc<Context>) -> Result<Self, Error> {
        if !context.supported.subgroups_of_32 {
            let text = "the wave model runs a wave as two subgroups of 32, and the device's \
                        subgroups aren't 32 invocations with ballots and shuffles";
            return Err(Error::Unsupported(text.into()));
        }
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let params = HostBuffer::create(&context, u64::from(PARAM_USER_WORDS) * 4, usage)?;
        let status = HostBuffer::create(&context, u64::from(STATUS_WORDS) * 4, usage)?;
        Ok(Self {
            commands: Commands::create(&context)?,
            memory: WaveMemory::create(Arc::clone(&context))?,
            pipelines: HashMap::new(),
            params,
            status,
            context,
        })
    }

    fn fits(&self, run: &WaveDispatch<'_>) -> Result<(), Error> {
        let limits = &self.context.properties.limits;
        if run.shared_bytes > limits.max_compute_shared_memory_size {
            return Err(Error::Unsupported(format!(
                "the wave model's {} bytes of workgroup memory, past the device's {}",
                run.shared_bytes, limits.max_compute_shared_memory_size
            )));
        }
        if run.invocations > limits.max_compute_work_group_invocations
            || run.invocations > limits.max_compute_work_group_size[0]
        {
            return Err(Error::Unsupported(format!(
                "the wave model's groups of {} invocations, past the device's limits",
                run.invocations
            )));
        }
        Ok(())
    }

    /// Runs one dispatch over the guest's memory as `sections` holds it, and waits for it.
    pub fn run(
        &mut self,
        run: &WaveDispatch<'_>,
        sections: &dyn GuestSections,
    ) -> Result<(), Error> {
        self.fits(run)?;
        let (table, table_bytes) = self.memory.sync(sections)?;
        let mut kinds = vec![(PARAMS_BINDING, STORAGE, 1), (MAP_BINDING, STORAGE, 1)];
        kinds.push((STATUS_BINDING, STORAGE, 1));
        if run.gds.is_some() {
            kinds.push((GDS_BINDING, STORAGE, 1));
        }
        if !self.pipelines.contains_key(&run.key) {
            let objects = Objects::create(&self.context, run.spirv, &kinds)?;
            self.pipelines.insert(run.key, objects);
        }
        let objects = self.pipelines.get(&run.key);
        let objects = objects.ok_or_else(|| Error::Driver("a pipeline was not kept".into()))?;
        let words = self.params.bytes_mut();
        words.fill(0);
        for (at, word) in run.user.iter().take(PARAM_USER_WORDS as usize).enumerate() {
            words[at * 4..at * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        self.status.bytes_mut().fill(0);
        let mut buffers = vec![
            (PARAMS_BINDING, self.params.buffer, self.params.size),
            (MAP_BINDING, table, table_bytes),
            (STATUS_BINDING, self.status.buffer, self.status.size),
        ];
        if let Some(gds) = run.gds {
            buffers.push((GDS_BINDING, gds, vk::WHOLE_SIZE));
        }
        for (binding, buffer, bytes) in buffers {
            let info = [vk::DescriptorBufferInfo::default()
                .buffer(buffer)
                .offset(0)
                .range(bytes)];
            let write = [vk::WriteDescriptorSet::default()
                .dst_set(objects.set)
                .dst_binding(binding)
                .descriptor_type(STORAGE)
                .buffer_info(&info)];
            // SAFETY: the set and the buffer are live, and no submitted work uses the set: every
            // dispatch is waited for.
            unsafe { self.context.device.update_descriptor_sets(&write, &[]) };
        }
        let device = &self.context.device;
        let (pipeline, layout, set) = (objects.pipeline, objects.layout, objects.set);
        let [x, y, z] = run.groups;
        let written = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(vk::AccessFlags::HOST_READ)];
        self.commands.run(None, None, |command| {
            // SAFETY: the command buffer is recording, and everything it names stays alive
            // until `run` has waited for the device.
            unsafe {
                let point = vk::PipelineBindPoint::COMPUTE;
                device.cmd_bind_pipeline(command, point, pipeline);
                device.cmd_bind_descriptor_sets(command, point, layout, 0, &[set], &[]);
                device.cmd_dispatch(command, x, y, z);
                let (from, to) = (
                    vk::PipelineStageFlags::COMPUTE_SHADER,
                    vk::PipelineStageFlags::HOST,
                );
                let flags = vk::DependencyFlags::empty();
                device.cmd_pipeline_barrier(command, from, to, flags, &written, &[], &[]);
            }
            Ok(())
        })?;
        self.status_flags()
    }

    fn status_flags(&self) -> Result<(), Error> {
        let bytes = self.status.bytes();
        let word = |at: u32| {
            let at = at as usize * 4;
            let found = bytes.get(at..at + 4).and_then(|it| it.try_into().ok());
            found.map(u32::from_le_bytes).unwrap_or_default()
        };
        let flags = word(STATUS_FLAGS);
        if flags == 0 {
            return Ok(());
        }
        let address = u64::from(word(STATUS_ADDRESS)) | u64::from(word(STATUS_ADDRESS + 1)) << 32;
        let named = [
            (
                FLAG_UNMAPPED,
                "read or wrote guest memory no committed run holds",
            ),
            (
                FLAG_SWIZZLED,
                "used a swizzled buffer V#, which the wave model doesn't address",
            ),
            (
                FLAG_FORMAT,
                "used a packed buffer format the wave model doesn't convert",
            ),
        ];
        let reasons: Vec<&str> = (named.iter())
            .filter(|(flag, _)| flags & flag != 0)
            .map(|(_, reason)| *reason)
            .collect();
        Err(Error::Unsupported(format!(
            "the wave model's dispatch {} (last at guest address {address:#x})",
            reasons.join(", and ")
        )))
    }
}
