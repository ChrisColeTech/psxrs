//! One wave-model dispatch as the renderer hands it to the runner (`compute_wave_images.rs`).

use ash::vk;
use shader::WaveModule;

use crate::services::platform::WaveDispatch;

/// A wave-model dispatch: its module, user data, groups and writes (`compute_wave_writes.rs`).
pub(crate) struct WaveRun<'a> {
    pub module: &'a WaveModule,
    /// Names the module's pipeline across dispatches.
    pub key: u64,
    pub user: &'a [u32],
    pub groups: [u32; 3],
    pub gds: Option<vk::Buffer>,
    pub writes: Option<&'a [(u64, u64)]>,
}

pub(super) fn dispatch<'a>(run: &'a WaveRun<'_>, params: &'a [u32]) -> WaveDispatch<'a> {
    WaveDispatch {
        key: run.key,
        spirv: &run.module.spirv,
        invocations: run.module.invocations(),
        shared_bytes: run.module.shared_bytes,
        params,
        groups: run.groups,
        gds: run.gds,
        writes: run.writes,
    }
}
