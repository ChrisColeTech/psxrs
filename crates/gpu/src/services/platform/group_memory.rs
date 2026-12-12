//! The buffer a cut lane module (`shader::CutForms`) carries each group's shared memory in from
//! its first dispatch to its second. Its contents live only between the two, which the queue
//! orders, so one buffer serves every cut dispatch. A larger one is made when a dispatch needs
//! more; the smaller ones are kept until the compute objects go, since a run still in flight
//! may use them (they only grow, to a power of two, so there are few).

use ash::vk;

use super::compute::Compute;
use super::resources::HostBuffer;
use crate::model::Error;

impl Compute {
    /// A buffer of at least `bytes` for a cut dispatch's group memory.
    pub fn group_memory(&mut self, bytes: u64) -> Result<vk::Buffer, Error> {
        if let Some(last) = self.group_memory.last().filter(|it| it.size >= bytes) {
            return Ok(last.buffer);
        }
        let size = bytes.max(1).checked_next_power_of_two().unwrap_or(bytes);
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        // In the card's memory: the device alone reads and writes it.
        let made = HostBuffer::device_near(&self.context, size, usage)?;
        let buffer = made.buffer;
        self.group_memory.push(made);
        Ok(buffer)
    }
}
