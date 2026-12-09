//! A submission's texture read cache (`pool.rs`): bytes read once, so a repeat with no write
//! since is no read and no compare (`docs/waves/M7.md` §21).

use os::watch::Stamp;

use super::Pool;
use crate::services::renderer::request::TextureBytes;

impl Pool {
    /// The bytes of `count` at `address`, when they were read and nothing has written since.
    pub fn cached_texture(
        &self,
        address: u64,
        count: u64,
    ) -> Option<(TextureBytes, Option<Stamp>)> {
        self.textures.get(&(address, count)).cloned()
    }

    /// Keeps `bytes` for the rest of the submission, unless a store or a boundary drops them.
    pub fn cache_texture(
        &mut self,
        address: u64,
        count: u64,
        bytes: TextureBytes,
        stamp: Option<Stamp>,
    ) {
        let length = bytes.bytes().len();
        if self.texture_bytes + length > crate::constants::TEXTURE_READ_CACHE_BYTES {
            self.forget_textures();
        }
        self.texture_bytes += length;
        self.textures.insert((address, count), (bytes, stamp));
    }

    /// A write may have changed any of them: no cached read is used again.
    pub fn forget_textures(&mut self) {
        self.textures.clear();
        self.texture_bytes = 0;
    }
}
