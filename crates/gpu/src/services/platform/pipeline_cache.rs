//! The device's one `VkPipelineCache`, shared by every pipeline it makes, and kept on disk per
//! title (docs/12 F9; Kyty's `--shader-cache` keeps pipelines on disk the same way). A file is
//! merged in only after our wrapper (magic, format, payload length and SHA-256) and the Vulkan
//! header inside it (header version ONE, vendor, device, `pipelineCacheUUID`) match this
//! device, and our stored driver version matches too: a stale or foreign file is never handed
//! to the driver; the cache then starts empty and says why.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ash::vk;
use sha2::{Digest, Sha256};

use super::context::vk_error;
use crate::model::Error;

const MAGIC: &[u8; 8] = b"PSXRSPC1";
const FORMAT: u32 = 1;
/// Magic, format, driver version, payload length, payload SHA-256.
const WRAPPER_BYTES: usize = 8 + 4 + 4 + 8 + 32;
/// The Vulkan pipeline-cache header: length, version, vendor, device, UUID.
const VULKAN_HEADER_BYTES: usize = 32;

/// What a cache file must have been made by.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Maker {
    pub vendor: u32,
    pub device: u32,
    pub driver: u32,
    pub uuid: [u8; 16],
}

impl Maker {
    pub fn of(properties: &vk::PhysicalDeviceProperties) -> Self {
        Self {
            vendor: properties.vendor_id,
            device: properties.device_id,
            driver: properties.driver_version,
            uuid: properties.pipeline_cache_uuid,
        }
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A cache file's bytes for `payload` (the driver's cache data).
pub(crate) fn wrap(maker: &Maker, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(WRAPPER_BYTES + payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&FORMAT.to_le_bytes());
    bytes.extend_from_slice(&maker.driver.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&Sha256::digest(payload));
    bytes.extend_from_slice(payload);
    bytes
}

/// The driver data in a cache file made by `maker`, or why it must not be used.
pub(crate) fn unwrap<'a>(maker: &Maker, bytes: &'a [u8]) -> Result<&'a [u8], String> {
    if bytes.len() < WRAPPER_BYTES || &bytes[..8] != MAGIC {
        return Err("not a psxrs pipeline cache".to_owned());
    }
    if word(bytes, 8) != FORMAT {
        return Err(format!(
            "format {} (this host writes {FORMAT})",
            word(bytes, 8)
        ));
    }
    if word(bytes, 12) != maker.driver {
        return Err(format!(
            "made by driver {:#x}, this is {:#x}",
            word(bytes, 12),
            maker.driver
        ));
    }
    let mut length = [0u8; 8];
    length.copy_from_slice(&bytes[16..24]);
    let payload = &bytes[WRAPPER_BYTES..];
    if u64::from_le_bytes(length) != payload.len() as u64 {
        return Err("its length does not match (cut short?)".to_owned());
    }
    if Sha256::digest(payload).as_slice() != &bytes[24..56] {
        return Err("its contents do not match their hash".to_owned());
    }
    if payload.len() < VULKAN_HEADER_BYTES
        || (word(payload, 0) as usize) < VULKAN_HEADER_BYTES
        || word(payload, 4) != vk::PipelineCacheHeaderVersion::ONE.as_raw() as u32
    {
        return Err("its Vulkan cache header is not version ONE".to_owned());
    }
    if word(payload, 8) != maker.vendor || word(payload, 12) != maker.device {
        return Err("made by another GPU".to_owned());
    }
    if payload[16..32] != maker.uuid {
        return Err("made for another driver build (pipelineCacheUUID)".to_owned());
    }
    Ok(payload)
}

/// The device's cache, and the file it is kept in once one is named.
pub(crate) struct PipelineCache {
    handle: vk::PipelineCache,
    maker: Maker,
    file: Mutex<Option<PathBuf>>,
}

impl PipelineCache {
    pub fn create(device: &ash::Device, maker: Maker) -> Result<Self, Error> {
        let info = vk::PipelineCacheCreateInfo::default();
        // SAFETY: device is live; an empty cache needs no initial data.
        let handle = unsafe { device.create_pipeline_cache(&info, None) }
            .map_err(|error| vk_error("pipeline-cache creation", error))?;
        Ok(Self {
            handle,
            maker,
            file: Mutex::new(None),
        })
    }

    /// What every pipeline is made with.
    pub fn handle(&self) -> vk::PipelineCache {
        self.handle
    }

    /// Names the file the cache is kept in, and merges what a valid one holds. The line says
    /// what happened; a refused or unreadable file leaves the cache empty.
    pub fn load(&self, device: &ash::Device, path: &Path) -> Result<String, Error> {
        if let Ok(mut file) = self.file.lock() {
            *file = Some(path.to_path_buf());
        }
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Ok(format!(
                    "pipeline cache {}: empty ({error})",
                    path.display()
                ));
            }
        };
        let payload = match unwrap(&self.maker, &bytes) {
            Ok(payload) => payload,
            Err(why) => {
                return Ok(format!(
                    "pipeline cache {}: not used: {why}",
                    path.display()
                ));
            }
        };
        let info = vk::PipelineCacheCreateInfo::default().initial_data(payload);
        // SAFETY: payload is live through the call and was checked against this device.
        let loaded = unsafe { device.create_pipeline_cache(&info, None) }
            .map_err(|error| vk_error("pipeline-cache load", error))?;
        // SAFETY: both caches are this device's; nothing uses `handle` yet (load runs when the
        // host is made, before any pipeline).
        let merged = unsafe { device.merge_pipeline_caches(self.handle, &[loaded]) };
        // SAFETY: `loaded` is ours and no longer used.
        unsafe { device.destroy_pipeline_cache(loaded, None) };
        merged.map_err(|error| vk_error("pipeline-cache merge", error))?;
        Ok(format!(
            "pipeline cache {}: {} bytes loaded",
            path.display(),
            payload.len()
        ))
    }

    /// Writes the cache to its file (a temporary file, then a rename), when one is named.
    pub fn save(&self, device: &ash::Device) -> Result<(), String> {
        let Some(path) = self.file.lock().ok().and_then(|file| file.clone()) else {
            return Ok(());
        };
        // SAFETY: the cache is this device's and live.
        let payload = unsafe { device.get_pipeline_cache_data(self.handle) }
            .map_err(|error| format!("pipeline cache data: {error}"))?;
        let failed = |error: std::io::Error| format!("{}: {error}", path.display());
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let staged = path.with_extension("tmp");
        std::fs::write(&staged, wrap(&self.maker, &payload)).map_err(failed)?;
        std::fs::rename(&staged, &path).map_err(failed)
    }

    /// Saves (a failure is printed, never fatal), then destroys the cache.
    pub fn finish(&self, device: &ash::Device) {
        if let Err(error) = self.save(device) {
            eprintln!("pipeline cache not saved: {error}");
        }
        // SAFETY: no pipeline is being made: the device is about to be destroyed.
        unsafe { device.destroy_pipeline_cache(self.handle, None) };
    }
}

#[cfg(test)]
#[path = "tests/pipeline_cache.rs"]
mod tests;
