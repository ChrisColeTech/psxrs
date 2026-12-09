//! One recording slot's pools. Every draw leases its pool; completion alone is insufficient
//! to reset while a lease remains. Pending state also prevents reset after an early lease drop.
use super::descriptor_capacity::Capacity;
use super::descriptor_device::{DescriptorDevice, VulkanDescriptors};
use crate::constants::descriptors as words;
use crate::model::Error;
use crate::services::platform::context::Context;
use ash::vk;
use std::sync::Arc;

#[path = "descriptor_recycle.rs"]
mod recycle;

struct Pool {
    device: Arc<dyn DescriptorDevice>,
    handle: vk::DescriptorPool,
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.device.destroy(self.handle);
    }
}
pub(super) struct Lease {
    _pool: Option<Arc<Pool>>,
}
pub(super) struct Allocation {
    pub sets: Vec<vk::DescriptorSet>,
    pub lease: Lease,
}
struct Block {
    pool: Arc<Pool>,
    capacity: Capacity,
    remaining: Capacity,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Counts {
    pub created: u64,
    pub destroyed: u64,
    pub allocations: u64,
    pub resets: u64,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum State {
    Ready,
    Recording,
    Pending,
    Poisoned,
}

pub(super) struct DescriptorArena {
    device: Arc<dyn DescriptorDevice>,
    blocks: Vec<Block>,
    state: State,
    pub counts: Counts,
    pub epoch: u64,
}

impl DescriptorArena {
    pub fn new(context: &Arc<Context>) -> Self {
        Self::with_device(Arc::new(VulkanDescriptors(Arc::clone(context))))
    }

    fn with_device(device: Arc<dyn DescriptorDevice>) -> Self {
        Self {
            device,
            blocks: Vec::new(),
            state: State::Ready,
            counts: Counts::default(),
            epoch: 0,
        }
    }

    pub fn check(&self) -> Result<(), Error> {
        match self.state {
            State::Poisoned => Err(Error::Driver(words::POISONED.into())),
            State::Pending => Err(Error::Driver(words::BUSY.into())),
            _ => Ok(()),
        }
    }

    fn append(&mut self, needed: Capacity) -> Result<usize, Error> {
        let capacity = needed.block();
        let handle = self.device.create(capacity)?;
        let pool = Arc::new(Pool {
            device: Arc::clone(&self.device),
            handle,
        });
        self.counts.created += 1;
        self.blocks.push(Block {
            pool,
            capacity,
            remaining: capacity,
        });
        Ok(self.blocks.len() - 1)
    }

    pub fn allocate(
        &mut self,
        layouts: &[vk::DescriptorSetLayout],
        needed: Capacity,
    ) -> Result<Allocation, Error> {
        self.check()?;
        if layouts.len() as u64 != u64::from(needed.sets) {
            return Err(Error::Driver(words::LAYOUTS.into()));
        }
        if layouts.is_empty() {
            if needed.kinds != [0; 5] {
                return Err(Error::Driver(words::LAYOUTS.into()));
            }
            return Ok(Allocation {
                sets: Vec::new(),
                lease: Lease { _pool: None },
            });
        }
        self.state = State::Recording;
        let index = self
            .blocks
            .iter()
            .position(|block| block.remaining.fits(needed));
        let index = match index {
            Some(index) => index,
            None => self.append(needed)?,
        };
        match self.at(index, layouts, needed) {
            Err(Error::Vulkan { code, .. })
                if code == vk::Result::ERROR_OUT_OF_POOL_MEMORY.as_raw()
                    || code == vk::Result::ERROR_FRAGMENTED_POOL.as_raw() =>
            {
                // Exactly one retry, on a fresh block; never recycle an exhausted live block.
                self.blocks[index].remaining = Capacity::default();
                let fresh = self.append(needed)?;
                self.at(fresh, layouts, needed)
            }
            result => result,
        }
    }

    fn at(
        &mut self,
        index: usize,
        layouts: &[vk::DescriptorSetLayout],
        needed: Capacity,
    ) -> Result<Allocation, Error> {
        let block = &mut self.blocks[index];
        block.remaining.take(needed)?;
        self.counts.allocations += 1;
        let sets = self.device.allocate(block.pool.handle, layouts)?;
        if sets.len() != layouts.len() {
            return Err(Error::Driver(words::ALLOCATED.into()));
        }
        Ok(Allocation {
            sets,
            lease: Lease {
                _pool: Some(Arc::clone(&block.pool)),
            },
        })
    }
}

#[cfg(test)]
#[path = "tests/descriptor_arena.rs"]
mod tests;
