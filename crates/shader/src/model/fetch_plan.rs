//! What a draw works out on the CPU before a module with formatted loads can be compiled and
//! drawn with: each load's V#, from the program's own scalar code (docs/waves/RDNA.md, R3).

use super::draw_values::{DrawValues, ReadDword};
use super::{BufferShape, Error, FetchedBuffer, Generation, Program, ValueId};

/// A program's formatted loads and the values their V#s come from. It depends on nothing but
/// the program, so it is made once and then evaluated for each draw.
#[derive(Clone, Debug)]
pub struct FetchPlan {
    program: Program,
    /// The instruction set the program was decoded from, which fixes an address's high bits
    /// (`Generation::address_high_mask`).
    generation: Generation,
    /// The values the loads need, in the order they can be evaluated in.
    needed: Vec<ValueId>,
}

/// `roots` and every value they are computed from, in an order that evaluates operands first.
pub(super) fn needed(program: &Program, roots: impl IntoIterator<Item = ValueId>) -> Vec<ValueId> {
    let mut reached = vec![false; program.values.len()];
    let mut open: Vec<ValueId> = roots.into_iter().collect();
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
    needed.collect()
}

impl FetchPlan {
    pub(crate) fn new(program: Program, generation: Generation) -> Self {
        let roots = program.formatted.iter().flat_map(|load| {
            let words = load.descriptor.into_iter();
            words.chain([load.index, load.scalar_offset])
        });
        let needed = needed(&program, roots);
        Self {
            program,
            generation,
            needed,
        }
    }

    /// How many formatted loads the program has.
    pub fn loads(&self) -> usize {
        self.program.formatted.len()
    }

    /// Every load's V# for a draw, in the order of `ShaderRegisters::buffer_shapes`.
    pub fn evaluate(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<FetchedBuffer>, Error> {
        let mut draw = DrawValues::new(&self.program, user_data, read, self.generation);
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
                Ok(FetchedBuffer {
                    shape: BufferShape::of(descriptor)?,
                    descriptor,
                    offset: u32::from(load.offset),
                    scalar_offset: word(load.scalar_offset, "a formatted load's scalar offset")?,
                    index: draw.index(load.index),
                })
            })
            .collect()
    }
}
