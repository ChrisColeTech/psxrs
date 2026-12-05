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
    pub exports: Vec<ExportManifest>,
    pub imports: Vec<ImportPlan>,
    pub patches: Vec<PatchManifest>,
    pub fallbacks: Vec<FallbackManifest>,
    pub runtime: RuntimeHooks,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModuleManifest {
    pub path: String,
    pub main: bool,
    pub original_base: u64,
    pub selected_base: u64,
    pub entry: u64,
    pub tls_slot: Option<u64>,
    pub tls: Option<TlsManifest>,
    pub initializer: Option<u64>,
    pub finalizer: Option<u64>,
    pub output: String,
    pub sha256: String,
    pub segments: Vec<SegmentManifest>,
    /// The unwind header and records at their mapped addresses (`sceKernelGetModuleInfoFromAddr`).
    #[serde(default)]
    pub eh_frame: Option<EhManifest>,
    /// Only for a module that the title loads while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<LateManifest>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct LateManifest {
    /// Why it cannot be loaded, if it cannot.
    pub refused: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct EhManifest {
    pub header_address: u64,
    pub header_size: u64,
    pub frame_address: u64,
    pub frame_size: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuntimeHooks {
    pub initializers: Vec<u64>,
    pub finalizers: Vec<u64>,
    pub tls_callbacks: Vec<u64>,
    pub main: u64,
    pub thread_entry: Option<u64>,
    pub callback: Option<u64>,
    pub red_zone_leaf: Option<u64>,
    pub process_parameters: Option<u64>,
    pub main_stack_size: u64,
    pub boundary: Option<BoundaryManifest>,
    /// A manifest made before W-ABI has none: PS4's.
    #[serde(default)]
    pub guest: GuestSpace,
}

/// The guest's address space (W-ABI): `window` bytes from 0 are where its memory is mapped;
/// the lifted code accepts addresses below `span`, and the rest of the span is held reserved and
/// inaccessible, so an access there faults by name. Both are given to a package at link.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GuestSpace {
    pub window: u64,
    pub span: u64,
}

impl Default for GuestSpace {
    fn default() -> Self {
        crate::constants::GUEST_PS4
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BoundaryManifest {
    pub name: String,
    pub address: u64,
    pub callsite: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TlsManifest {
    pub module_id: u64,
    pub image: u64,
    pub file_size: u64,
    pub memory_size: u64,
    pub alignment: u64,
    pub offset_from_tcb: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SegmentManifest {
    pub address: u64,
    pub size: u64,
    pub flags: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ExportManifest {
    pub module: String,
    pub library: String,
    pub nid: String,
    pub address: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImportResolution {
    BundledGuest,
    HostLibrary,
    Missing,
    /// `provider` is a late module: the slot gets its address when the title loads it.
    Deferred,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ImportPlan {
    pub requester: String,
    pub slot: u64,
    pub nid: String,
    pub library: String,
    pub resolution: ImportResolution,
    pub provider: Option<String>,
    pub symbol_kind: u8,
    pub relocation_kind: u32,
    /// Added to the resolved address when the slot is bound (the relocation's addend).
    #[serde(default)]
    pub addend: i64,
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

impl ExportManifest {
    /// Whether this export is the one a bundled import binds to: the provider module's export of
    /// the import's NID, from the import's library or the library it is aliased to
    /// (`constants::LIBRARY_ALIASES`).
    pub fn provides(&self, import: &ImportPlan) -> bool {
        let library = self.library == import.library
            || crate::constants::LIBRARY_ALIASES
                .iter()
                .any(|(from, to)| *from == import.library && *to == self.library);
        library && self.nid == import.nid && Some(&self.module) == import.provider.as_ref()
    }
}

impl NativeManifest {
    pub fn to_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}
