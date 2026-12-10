#[path = "../../../src/services/renderer/gfx10/resource_textures.rs"]
mod ps5;
#[path = "../../../src/services/renderer/request.rs"]
pub mod request;
#[path = "../../../src/services/renderer/texture_reads.rs"]
pub mod texture_reads;
#[path = "../../../src/services/renderer/textures.rs"]
pub mod textures;

pub mod bound {
    pub type Lookup<'a> =
        &'a dyn Fn(&super::request::TextureKey) -> Option<super::request::KeptTexture>;
}

// Allocation and transport adapters only. The real adapters' range/error tests also run in
// gpu's library suite; these deliberately use no pool cache and no process-memory API.
pub mod pool {
    #[derive(Default)]
    pub struct Pool {
        _unused: (),
    }
    impl Pool {
        pub fn take(&mut self, length: usize) -> Vec<u8> {
            vec![0; length]
        }
        pub fn keep(&mut self, _: Vec<u8>) {}
    }
    pub struct Patch {
        pub bytes: Vec<u8>,
        pub differ: Vec<(usize, usize)>,
    }
    impl Patch {
        pub fn into_bytes(self, kept: &[u8]) -> Vec<u8> {
            if self.bytes.is_empty() {
                kept.to_vec()
            } else {
                self.bytes
            }
        }
    }
    /// Page-granular re-reads are not part of these cases: memory can't say, so every changed
    /// texture is read whole, as before.
    pub fn patched(
        _: &[u8],
        _: (&dyn os::GuestAccess, &mut Pool),
        _: (u64, u64),
        _: (os::watch::Stamp, crate::services::measured::Kind),
    ) -> Result<Option<Patch>, crate::model::Error> {
        Ok(None)
    }
}
pub mod stages {
    use crate::model::Error;
    use os::GuestAccess;
    pub fn within_limit(address: u64, count: u64) -> Result<(), Error> {
        if count > 1 << 28 {
            return Err(Error::Guest(format!(
                "a draw reads {count:#x} bytes at {address:#x}"
            )));
        }
        Ok(())
    }
    pub fn read_into(
        memory: &dyn GuestAccess,
        address: u64,
        count: u64,
        buffer: &mut dyn FnMut(usize) -> Vec<u8>,
    ) -> Result<Vec<u8>, Error> {
        within_limit(address, count)?;
        let mut bytes = buffer(count as usize);
        memory
            .read(address, &mut bytes)
            .map_err(|error| Error::Guest(error.to_string()))?;
        Ok(bytes)
    }
}

#[path = "cases.rs"]
mod cases;
