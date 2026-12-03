#![allow(clippy::expect_used)]
use super::super::{Capacity, DescriptorDevice};
use crate::model::Error;
use ash::vk::{self, Handle};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

#[derive(Default)]
pub struct State {
    pub pools: HashMap<u64, Capacity>,
    pub created: usize,
    pub destroyed: usize,
    pub allocations: usize,
    pub resets: usize,
    pub errors: VecDeque<vk::Result>,
    pub create_error: Option<vk::Result>,
    pub reset_error: Option<vk::Result>,
    pub pending: bool,
    next_set: u64,
}
#[derive(Default)]
pub struct Fake(pub Mutex<State>);
fn error(code: vk::Result) -> Error {
    Error::Vulkan {
        operation: "injected descriptor failure",
        code: code.as_raw(),
    }
}

impl DescriptorDevice for Fake {
    fn create(&self, capacity: Capacity) -> Result<vk::DescriptorPool, Error> {
        let mut state = self.0.lock().expect("state");
        if let Some(code) = state.create_error.take() {
            return Err(error(code));
        }
        state.created += 1;
        let id = state.created as u64;
        state.pools.insert(id, capacity);
        Ok(vk::DescriptorPool::from_raw(id))
    }
    fn allocate(
        &self,
        pool: vk::DescriptorPool,
        layouts: &[vk::DescriptorSetLayout],
    ) -> Result<Vec<vk::DescriptorSet>, Error> {
        let mut state = self.0.lock().expect("state");
        assert!(state.pools.contains_key(&pool.as_raw()));
        state.allocations += 1;
        if let Some(code) = state.errors.pop_front() {
            return Err(error(code));
        }
        Ok(layouts
            .iter()
            .map(|_| {
                state.next_set += 1;
                vk::DescriptorSet::from_raw(state.next_set)
            })
            .collect())
    }
    fn reset(&self, pool: vk::DescriptorPool) -> Result<(), Error> {
        let mut state = self.0.lock().expect("state");
        assert!(!state.pending, "reset reached device before completion");
        assert!(state.pools.contains_key(&pool.as_raw()));
        if let Some(code) = state.reset_error.take() {
            return Err(error(code));
        }
        state.resets += 1;
        Ok(())
    }
    fn destroy(&self, pool: vk::DescriptorPool) {
        let mut state = self.0.lock().expect("state");
        assert!(!state.pending, "destroyed a pending pool");
        assert!(state.pools.remove(&pool.as_raw()).is_some(), "destroy once");
        state.destroyed += 1;
    }
}
