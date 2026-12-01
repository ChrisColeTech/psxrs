//! What a draw works out on the CPU before a module with formatted loads can be compiled and
//! drawn with: each load's V#, from the program's own scalar code (docs/waves/RDNA.md, R3).

use super::draw_values::{DrawValues, ReadDword};
use super::{
    BufferAccess, BufferElement, BufferShape, DispatchBuffer, Error, FetchedBuffer, Program,
    ValueId,
};

/// A program's formatted loads and the values their V#s come from. It depends on nothing but
/// the program, so it is made once and then evaluated for each draw.
#[derive(Clone, Debug)]
pub struct FetchPlan {
    program: Program,
    /// The values the loads need, in the order they can be evaluated in.
    needed: Vec<ValueId>,
}

impl FetchPlan {
    pub(crate) fn new(program: Program) -> Self {
        let mut reached = vec![false; program.values.len()];
        let mut open: Vec<ValueId> = Vec::new();
        for load in &program.formatted {
            open.extend(load.descriptor);
            open.extend([load.index, load.scalar_offset]);
        }
        while let Some(id) = open.pop() {
            let index = id.0 as usize;
            if let (Some(flag @ false), Some(value)) =
                (reached.get_mut(index), program.values.get(index))
            {
                *flag = true;
                open.extend(value.kind.operands());
            }
        }
        // Operands come before their users, so this order evaluates them first.
        let needed = (0..).map(ValueId).zip(&reached);
        let needed = needed.filter(|(_, reached)| **reached).map(|(id, _)| id);
        let needed = needed.collect();
        Self { program, needed }
    }

    /// How many formatted loads the program has. In a compute program, this counts every
    /// buffer access that isn't a scalar load.
    pub fn loads(&self) -> usize {
        self.program.formatted.len()
    }

    /// Every load's V# for a draw, in the order of `ShaderRegisters::buffer_shapes`.
    pub fn evaluate(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<FetchedBuffer>, Error> {
        let buffers = self.evaluate_dispatch(user_data, read)?;
        let fetched = buffers.into_iter().map(|buffer| match buffer.access {
            BufferAccess::FETCH => Ok(buffer.buffer),
            other => Err(Error::InvalidIr(format!(
                "a draw can't supply a buffer access of this kind: {other:?}"
            ))),
        });
        fetched.collect()
    }

    /// The same for a dispatch, whose program can also store and access dwords.
    pub fn evaluate_dispatch(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<DispatchBuffer>, Error> {
        let mut draw = DrawValues::new(&self.program, user_data, read);
        for id in &self.needed {
            draw.add(*id)?;
        }
        let word = |id: ValueId, what: &str| {
            draw.word(id).ok_or_else(|| {
                let text = format!("{what} (value {}) is not the same for a whole draw", id.0);
                Error::InvalidIr(text)
            })
        };
        let loads = self.program.formatted.iter().enumerate();
        loads
            .map(|(number, load)| {
                let mut descriptor = [0; 4];
                for (slot, id) in descriptor.iter_mut().zip(load.descriptor) {
                    *slot = word(id, &format!("the V# of formatted load {number}"))?;
                }
                let shape = match load.access.element {
                    BufferElement::Formatted => BufferShape::of(descriptor)?,
                    BufferElement::Dwords(_) => BufferShape::of_dwords(descriptor)?,
                };
                let buffer = FetchedBuffer {
                    shape,
                    descriptor,
                    offset: u32::from(load.offset),
                    scalar_offset: word(load.scalar_offset, "a formatted load's scalar offset")?,
                    index: draw.index(load.index),
                };
                Ok(DispatchBuffer {
                    buffer,
                    access: load.access,
                })
            })
            .collect()
    }
}
