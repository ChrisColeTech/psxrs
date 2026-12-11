//! A dispatch's inputs on the lane path (docs/waves/W1c.md §1): the same words, descriptors and
//! memory `check` reads, read the same way, without its three proofs (stores apart from loads,
//! no two invocations storing one byte, every access provably in range).
//!
//! **Why that is sound.** The proofs exist because one invocation here does not run in step
//! with the rest of its wave. A console's waves race each other in just the same way, and the
//! module itself bounds every buffer access by its binding's length (D4,
//! `backend/spirv/draw.rs` `bounded`), so an access past a V#'s range reads 0 and drops its
//! store as GCN does. What differs is only the order inside one wave, which the comparison
//! harness measures (`docs/waves/W1c.md` §2). What the module can't express is still refused
//! by name: a swizzled V#, one that adds the lane number, a T# of another type than the module
//! was compiled for, and a formatted load of another shape.

use super::DispatchInputs;
use super::dispatch_descriptors::Descriptors;
use super::dispatch_memory::DispatchMemory;
use super::dispatch_module::DispatchModule;
use super::draw_values::{DrawValues, ReadDword};
use super::{BoundMemory, Error};

impl DispatchModule {
    /// Everything one dispatch binds on the lane path. `dispatch.bindings` must hold each
    /// buffer binding's memory (`buffer_memory`); `dispatch.others` is not read. `read` reads a
    /// dword of guest memory, each address at most once per call. The memory answered is each
    /// buffer's and each formatted load's; an image's surface is the runner's to find.
    pub fn lane_inputs<'a>(
        &'a self,
        dispatch: &DispatchMemory<'a>,
        read: ReadDword<'_>,
    ) -> Result<DispatchInputs<'a>, Error> {
        let groups = self.groups(dispatch)?;
        let mut tables = std::collections::BTreeMap::new();
        let mut once = |address| *tables.entry(address).or_insert_with(|| read(address));
        let mut values = DrawValues::new(
            &self.shader.ir,
            dispatch.user_data,
            &mut once,
            self.generation,
        );
        let fetched = self.fetched_for(dispatch, &mut values)?;
        let words = self.words(dispatch, &mut values, &fetched)?;
        let descriptors = Descriptors::read(self, dispatch, &mut values)?;
        drop(values);
        let buffers = descriptors.buffers.iter().map(|it| it.0);
        let mut memory = Vec::new();
        for binding in buffers.chain(fetched.iter().map(|it| it.0)) {
            let range = dispatch.bound(binding)?;
            memory.push(BoundMemory { binding, range });
        }
        Ok(DispatchInputs {
            spirv: &self.shader.spirv,
            resources: &self.shader.resources,
            first_group: dispatch.first_group,
            groups,
            user_data: dispatch.user_data.to_vec(),
            words,
            memory,
            buffers: descriptors.buffers,
            images: descriptors.images,
            samplers: descriptors.samplers,
            table_images: descriptors.tables,
            fetched,
            unordered_stores: false,
        })
    }
}
