//! Checked descriptor demand, in the same order as Vulkan pool sizes.
use ash::vk;

use crate::constants::descriptors as words;
use crate::model::Error;

pub(super) const KINDS: [vk::DescriptorType; 5] = [
    vk::DescriptorType::STORAGE_BUFFER,
    vk::DescriptorType::UNIFORM_BUFFER,
    vk::DescriptorType::SAMPLED_IMAGE,
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::SAMPLER,
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Capacity {
    pub sets: u32,
    pub kinds: [u32; 5],
}

impl Capacity {
    pub const NORMAL: Self = Self {
        sets: words::SETS,
        kinds: [words::PER_KIND; 5],
    };

    pub fn new(sets: usize) -> Result<Self, Error> {
        Ok(Self {
            sets: u32::try_from(sets).map_err(|_| Error::Driver(words::OVERFLOW.into()))?,
            kinds: [0; 5],
        })
    }

    pub fn add(&mut self, kind: vk::DescriptorType, count: u32) -> Result<(), Error> {
        let index = KINDS
            .iter()
            .position(|it| *it == kind)
            .ok_or_else(|| Error::Driver(words::KIND.into()))?;
        self.kinds[index] = self.kinds[index]
            .checked_add(count)
            .ok_or_else(|| Error::Driver(words::OVERFLOW.into()))?;
        Ok(())
    }

    pub fn fits(self, needed: Self) -> bool {
        self.sets >= needed.sets
            && self
                .kinds
                .iter()
                .zip(needed.kinds)
                .all(|(have, want)| *have >= want)
    }

    /// Called only after fits; checked subtraction also makes a bad caller a named error.
    pub fn take(&mut self, needed: Self) -> Result<(), Error> {
        if !self.fits(needed) {
            return Err(Error::Driver(words::OVERFLOW.into()));
        }
        self.sets -= needed.sets;
        for (have, want) in self.kinds.iter_mut().zip(needed.kinds) {
            *have -= want;
        }
        Ok(())
    }

    pub fn block(self) -> Self {
        Self {
            sets: self.sets.max(words::SETS),
            kinds: self.kinds.map(|n| n.max(words::PER_KIND)),
        }
    }
}
