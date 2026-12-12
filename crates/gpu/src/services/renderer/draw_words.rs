//! What a PS4 draw's first pass (cut 1, `draw_looks.rs`) worked out from its descriptors, for
//! its second pass to use instead of working it out again: each plan's words, read once, and
//! each texture's set-up with the kept texture whose stamp its look was made since. All of that
//! is this draw's only: `clear` when each draw's reads begin. Only the set-ups worked out from
//! T#s are kept across draws (`set_up`), as they depend on nothing else.

use shader::ImageShape;

use super::read_plan::{Plan, Scratch};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::kept::KeyMap;
use crate::services::renderer::request::{KeptTexture, TextureKey, TextureView};

/// The most T# set-ups kept; past it, all are let go.
const KEPT_SET_UPS: usize = 4096;

/// A texture's key and view as a program reads it, and its bytes' length.
pub(in crate::services::renderer) type SetUp = (TextureKey, TextureView, u64);

/// A texture as the first pass found it: its set-up, and the kept texture it looked since.
type Found = (Texture, ImageShape, SetUp, Option<KeptTexture>);
/// What the second pass takes of it.
pub(in crate::services::renderer) type Taken = (SetUp, Option<KeptTexture>);

/// One draw's words and found textures, as its first pass left them (`take_draw`).
pub(in crate::services::renderer) struct DrawPart {
    held: Vec<(usize, Vec<u32>, Scratch)>,
    textures: Vec<Found>,
}

#[derive(Default)]
pub(in crate::services::renderer) struct DrawWords {
    /// Prepared words by plan (its address) and the user data they were read with; the
    /// scratches stay for the next draw's words, so only `used` of them are this draw's.
    held: Vec<(usize, Vec<u32>, Scratch)>,
    used: usize,
    textures: Vec<Found>,
    /// Each T#'s set-up as a program shape reads it, kept across draws: worked out from the
    /// T# and the shape alone (`bound::set_up`), so an equal T# is an equal set-up. Working it
    /// out (the surface's layout) was 5 of 81 command-thread samples at the pier (FLWIN-DRAW
    /// D6).
    set_ups: KeyMap<(Texture, ImageShape), SetUp>,
}

fn place(plan: &Plan) -> usize {
    std::ptr::from_ref(plan) as usize
}

impl DrawWords {
    /// A draw's reads begin: nothing worked out for an earlier draw is used again but the T#
    /// set-ups.
    pub fn clear(&mut self) {
        self.used = 0;
        self.textures.clear();
    }

    /// The set-up of `texture` read as `shape`: kept, or worked out now and kept.
    pub fn set_up(&mut self, texture: &Texture, shape: ImageShape) -> Result<SetUp, Error> {
        if let Some(set_up) = self.set_ups.get(&(*texture, shape)) {
            return Ok(*set_up);
        }
        let set_up = super::bound::set_up(texture, shape)?;
        if self.set_ups.len() >= KEPT_SET_UPS {
            self.set_ups.clear();
        }
        self.set_ups.insert((*texture, shape), set_up);
        Ok(set_up)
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
        use crate::services::measured::{Span, spent};
        spent(Span::DescriptorWords, || {
            plan.prepare(scratch, user, memory)
        });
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

    /// What this draw's first pass worked out, taken, for its second pass on another thread
    /// (`docs/waves/BIND-FL.md`): nothing of it is left here.
    pub fn take_draw(&mut self) -> DrawPart {
        let mut held = std::mem::take(&mut self.held);
        held.truncate(self.used);
        self.used = 0;
        let textures = std::mem::take(&mut self.textures);
        DrawPart { held, textures }
    }

    /// What the draw's first pass worked out on another thread, for its second pass here.
    pub fn put_draw(&mut self, part: DrawPart) {
        self.used = part.held.len();
        self.held = part.held;
        self.textures = part.textures;
    }

    /// Keeps a texture's set-up, and the kept texture its look was made since, for this
    /// draw's second pass.
    pub fn found(&mut self, (texture, shape): (Texture, ImageShape), found: Taken) {
        self.textures.push((texture, shape, found.0, found.1));
    }

    /// The set-up of `texture` read as `shape` that this draw's first pass made, and the kept
    /// texture it looked since, taken: a texture used twice was found twice. The kept texture
    /// is the one the batched look's stamp belongs with; the device may keep a newer one by
    /// now, which this draw's first pass didn't look since.
    pub fn take_texture(&mut self, texture: &Texture, shape: ImageShape) -> Option<Taken> {
        let same = |found: &Found| found.0 == *texture && found.1 == shape;
        let at = self.textures.iter().position(same)?;
        let (_, _, set_up, kept) = self.textures.swap_remove(at);
        Some((set_up, kept))
    }
}

#[cfg(test)]
#[path = "tests/draw_words.rs"]
mod tests;
