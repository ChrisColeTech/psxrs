//! The device images made from textures in guest memory, kept between draws. Each holds the
//! bytes it was made from, and every use compares them with what memory holds now: a title
//! that changes a texture gets a new image, and an unchanged one costs a read and a compare.
//! The compare is exact (a checksum could miss a change). A PS4 draw compares as it reads
//! (`renderer/texture_reads.rs`) and brings a `Kept` texture when every byte matched; other
//! draws bring `New` bytes, compared here.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use os::watch::Stamp;

use super::kept_texture::KeptTexture;
#[path = "texture_batch.rs"]
mod batch;
#[path = "texture_room.rs"]
mod room;
#[path = "texture_storage.rs"]
mod storage;
#[path = "texture_uploads.rs"]
mod uploads;
use crate::constants::TEXTURE_CACHE_BYTES;
use crate::model::Error;
use crate::services::measured::{self, Compared};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Commands, Image, ImageBlocks};
use crate::services::renderer::request::{TextureBytes, TextureKey, TextureSpec};
use room::lock;

struct Held<I = Image> {
    image: Arc<I>,
    source: Arc<[u8]>,
    /// The write watch's look made before the read that gave `source` (READS.md (g)).
    stamp: Option<Stamp>,
    /// When it was last used, counted in uses.
    used: u64,
}

type Shared<I = Image> = Arc<Mutex<HashMap<TextureKey, Held<I>>>>;

/// A kept image adds no bytes. When eviction cannot run, skip the batch's
/// result vector and second map lock. A declined call leaves release to `images`.
fn single_use(
    bytes: u64,
    limit: u64,
    uses: &mut u64,
    release: impl FnOnce() -> Result<(), Error>,
) -> Result<bool, Error> {
    if bytes > limit {
        return Ok(false);
    }
    release()?;
    *uses += 1;
    #[cfg(test)]
    kept_texture::hit();
    Ok(true)
}

pub(super) struct Textures {
    /// Behind a lock of its own, so the interpreter can look while the recorder records
    /// (`kept_texture::KeptIndex`).
    held: Shared,
    /// The source bytes and image memory of everything held (`room::cost`), and the most
    /// they may be.
    bytes: u64,
    pub(super) limit: u64,
    uses: u64,
    /// The images made since `take_made`, and their memory.
    made: (usize, u64),
    /// The blocks the images' memory is cut from (`resources/image_blocks.rs`).
    blocks: ImageBlocks,
    commands: Commands,
    /// New images' uploads, sent and not waited for (`texture_uploads.rs`).
    uploads: uploads::Uploads,
    context: Arc<Context>,
}

impl Textures {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            held: Shared::default(),
            bytes: 0,
            limit: TEXTURE_CACHE_BYTES,
            uses: 0,
            made: (0, 0),
            blocks: ImageBlocks::default(),
            commands: Commands::create(context)?,
            uploads: uploads::Uploads::create(context)?,
            context: Arc::clone(context),
        })
    }

    /// The image of `texture`: a kept one, or made anew when there is none or its bytes have
    /// changed.
    pub fn image(&mut self, texture: &TextureSpec) -> Result<Arc<Image>, Error> {
        if let TextureBytes::Kept(kept) = &texture.bytes
            && single_use(self.bytes, self.limit, &mut self.uses, || {
                self.uploads.release_done()
            })?
        {
            return Ok(self.kept_image(texture, kept));
        }
        let mut made = self.images(&[texture])?;
        made.pop()
            .ok_or_else(|| Error::Driver("a texture upload made no image".into()))
    }

    /// The kept image of `texture`, when it has one with the same bytes; counted as a use.
    fn found(&mut self, texture: &TextureSpec) -> Option<Arc<Image>> {
        self.uses += 1;
        let (key, bytes) = match &texture.bytes {
            TextureBytes::Kept(kept) => return Some(self.kept_image(texture, kept)),
            TextureBytes::New(bytes) => (&texture.key, bytes),
        };
        let (shared, uses) = (Arc::clone(&self.held), self.uses);
        let mut map = lock(&shared);
        if let Some(held) = map.get_mut(key)
            && *held.source == **bytes
        {
            // The same bytes, read after this draw's look.
            held.stamp = texture.stamp;
            held.used = uses;
            measured::texture(key, bytes.len(), || Compared::Same);
            return Some(Arc::clone(&held.image));
        }
        let kept = Compared::different(map.contains_key(key));
        drop(map);
        measured::texture(key, bytes.len(), || kept);
        None
    }

    /// Keeps a new image of `texture`.
    fn hold(&mut self, texture: &TextureSpec, image: &Arc<Image>) {
        self.made.0 += 1;
        self.made.1 += image.bytes;
        let held = Held {
            image: Arc::clone(image),
            source: Arc::from(texture.bytes.bytes()),
            stamp: texture.stamp,
            used: self.uses,
        };
        self.bytes += held.cost();
        if let Some(old) = lock(&self.held).insert(texture.key, held) {
            self.bytes -= old.cost();
        }
    }

    /// A kept image whose every byte this draw's read matched. Since the lookup, its entry
    /// may have been let go or replaced by a newer image: only the same image counts as a use,
    /// and an older one is never put back. The draw shares it either way.
    /// Its entry takes this draw's look, made before the read that matched its bytes.
    fn kept_image(&mut self, texture: &TextureSpec, kept: &KeptTexture) -> Arc<Image> {
        reuse(
            &self.held,
            &texture.key,
            texture.stamp,
            self.uses,
            &kept.image,
            kept.source.len(),
        )
    }

    /// How many images were made since the last call, and their memory. A batch that shares
    /// one keeps it even when another has taken its place.
    pub fn take_made(&mut self) -> (usize, u64) {
        std::mem::take(&mut self.made)
    }
}

fn reuse<I>(
    shared: &Shared<I>,
    key: &TextureKey,
    stamp: Option<Stamp>,
    used: u64,
    image: &Arc<I>,
    bytes: usize,
) -> Arc<I> {
    measured::texture(key, bytes, || Compared::Same);
    #[cfg(test)]
    kept_texture::compared(bytes);
    if let Some(held) = lock(shared).get_mut(key)
        && Arc::ptr_eq(&held.image, image)
    {
        held.stamp = stamp;
        held.used = used;
    }
    Arc::clone(image)
}

#[cfg(test)]
#[path = "tests/kept_texture.rs"]
mod kept_texture;
#[cfg(test)]
#[path = "tests/kept_textures.rs"]
mod tests;
