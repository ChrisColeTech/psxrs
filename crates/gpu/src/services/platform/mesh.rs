//! `VK_EXT_mesh_shader`: a PS5 fast-launch draw (an NGG program with `GS_FAST_LAUNCH` 1 in
//! `VGT_SHADER_STAGES_EN`, which the console starts once for each primitive, with one vertex
//! and one primitive a subgroup) is drawn as mesh workgroups, one for each primitive: x is the
//! primitive, y the instance, z 1.
//!
//! reference-matched: AnyPS5 `Graphics/src/Draw.cpp:1889-1910` (one group a primitive for
//! fast launch, the grid from the device's `maxMeshWorkGroupCount` and total) and `:1370-1378`
//! (`MeshGridFor`, instances on y). A draw past one row of x is spread over z there, with the
//! program told the row; nothing here tells a program that, so such a draw is refused.

use ash::vk;

use crate::model::Error;

/// The device's limits on a mesh draw's workgroups.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MeshLimits {
    /// `maxMeshWorkGroupCount`: x, y and z.
    pub counts: [u32; 3],
    /// `maxMeshWorkGroupTotalCount`.
    pub total: u32,
}

impl MeshLimits {
    pub fn of(properties: &vk::PhysicalDeviceMeshShaderPropertiesEXT<'_>) -> Self {
        Self {
            counts: properties.max_mesh_work_group_count,
            total: properties.max_mesh_work_group_total_count,
        }
    }

    /// The workgroups of a draw of `groups` primitives and `instances` instances.
    pub fn grid(&self, groups: u32, instances: u32) -> Result<[u32; 3], Error> {
        let [across, down, _] = self.counts;
        let total = u64::from(groups) * u64::from(instances);
        if groups > across || instances > down || total > u64::from(self.total) {
            return Err(Error::Unsupported(format!(
                "a mesh draw of {groups} workgroups and {instances} instances, past the \
                 device's {across} x {down} (and {} in all)",
                self.total
            )));
        }
        Ok([groups, instances, 1])
    }
}

#[cfg(test)]
mod tests {
    use super::MeshLimits;

    #[test]
    fn a_grid_is_the_primitives_by_the_instances_within_the_limits() {
        let limits = MeshLimits {
            counts: [100, 4, 4],
            total: 200,
        };
        let grid = |groups, instances| limits.grid(groups, instances).map_err(|e| e.to_string());
        assert_eq!(grid(92, 1), Ok([92, 1, 1]));
        assert_eq!(grid(50, 4), Ok([50, 4, 1]));
        for (groups, instances) in [(101, 1), (10, 5), (100, 3)] {
            let error = limits.grid(groups, instances).expect_err("past a limit");
            assert!(error.to_string().contains("a mesh draw"), "{error}");
        }
    }
}
