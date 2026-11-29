use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NativeManifest {
    pub schema: u32,
    pub backend: String,
    pub console: String,
    pub title: String,
    pub title_id: String,
    pub image_sha256: String,
    pub modules: Vec<ModuleManifest>,
    pub imports: Vec<ImportPlan>,
    pub patches: Vec<PatchManifest>,
    pub fallbacks: Vec<FallbackManifest>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModuleManifest {
    pub path: String,
    pub main: bool,
    pub original_base: u64,
    pub selected_base: u64,
    pub entry: u64,
    pub tls_slot: Option<u64>,
    pub output: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportResolution {
    BundledGuest,
    HostLibrary,
    Missing,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ImportPlan {
    pub requester: String,
    pub nid: String,
    pub library: String,
    pub resolution: ImportResolution,
    pub provider: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PatchManifest {
    pub module: String,
    pub address: u64,
    pub size: usize,
    pub class: String,
    pub action: String,
    pub original: String,
    pub replacement: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FallbackManifest {
    pub class: String,
    pub reason: String,
    pub veh_class: String,
}

impl NativeManifest {
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}
