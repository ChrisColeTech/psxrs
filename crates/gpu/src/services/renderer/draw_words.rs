//! What a PS4 draw's first pass (cut 1, `draw_looks.rs`) worked out from its descriptors, for
//! its second pass to use instead of working it out again: each plan's words, read once, and
//! each texture's set-up. All of it is this draw's only: `clear` when each draw's reads begin.

use shader::ImageShape;

use super::read_plan::{Plan, Scratch};
use crate::model::descriptors::Texture;
use crate::services::renderer::request::{TextureKey, TextureView};

/// A texture's key and view as a program reads it, and its bytes' length.
pub(in crate::services::renderer) type SetUp = (TextureKey, TextureView, u64);

#[derive(Default)]
pub(in crate::services::renderer) struct DrawWords {
    /// Prepared words by plan (its address) and the user data they were read with; the
    /// scratches stay for the next draw's words, so only `used` of them are this draw's.
    held: Vec<(usize, Vec<u32>, Scratch)>,
    used: usize,
    textures: Vec<(Texture, ImageShape, SetUp)>,
}

fn place(plan: &Plan) -> usize {
    std::ptr::from_ref(plan) as usize
}

impl DrawWords {
    /// A draw's reads begin: nothing worked out for an earlier draw is used again.
    pub fn clear(&mut self) {
        self.used = 0;
        self.textures.clear();
    }

    /// Reads `plan`'s words for `user` once for this draw, and gives them to look at.
    pub fn prepare(&mut self, plan: &Plan, user: &[u32], memory: &dyn os::GuestAccess) -> &Scratch {
        if self.used == self.held.len() {
            self.held.push(Default::default());
        }
        let (at, users, scratch) = &mut self.held[self.used];
        self.used += 1;
        *at = place(plan);
        users.clear();
        users.extend_from_slice(user);
        plan.prepare(scratch, user, memory);
        scratch
    }

    /// The words prepared for `plan` and `user` in this draw, taken: they are used once.
    pub fn take(&mut self, plan: &Plan, user: &[u32]) -> Option<(usize, Scratch)> {
        let at = place(plan);
        let held = self.held[..self.used].iter_mut();
        let (index, (held_at, _, scratch)) = held
            .enumerate()
            .find(|(_, (held_at, users, _))| *held_at == at && users == user)?;
        *held_at = 0;
        Some((index, std::mem::take(scratch)))
    }

    /// Gives a taken scratch back, for the next draw's words.
    pub fn give_back(&mut self, index: usize, scratch: Scratch) {
        if let Some(held) = self.held.get_mut(index) {
            held.2 = scratch;
        }
    }

    /// Keeps a texture's set-up for this draw's second pass.
    pub fn set_up(&mut self, texture: Texture, shape: ImageShape, set_up: SetUp) {
        self.textures.push((texture, shape, set_up));
    }

    /// The set-up of `texture` read as `shape` that this draw's first pass made.
    pub fn texture(&self, texture: &Texture, shape: ImageShape) -> Option<SetUp> {
        let same = |(held, as_shape, _): &&(Texture, ImageShape, SetUp)| {
            held == texture && *as_shape == shape
        };
        self.textures
            .iter()
            .find(same)
            .map(|(_, _, set_up)| *set_up)
    }
}
