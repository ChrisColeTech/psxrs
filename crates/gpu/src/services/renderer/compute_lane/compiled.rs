//! A successful typed lane entry owns its immutable load endpoints. Never retain a
//! dispatch's live V# ranges, or look up a plan separately by pipeline hash.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use shader::{BoundMemory, DispatchModule, ShaderBinary, compile_lane};

use super::super::shader_dump;
use super::{Compiled, Numbered};

pub(super) struct Module {
    pub(super) shader: DispatchModule,
    pub(super) key: u64,
    reach: Option<Box<[(u32, u32)]>>,
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_LANE_REACH").is_ok_and(|value| value == "1"))
}

pub(super) fn compile(wanted: &Numbered, binary: &ShaderBinary, doubles: bool) -> Compiled {
    let mut binary = wanted.1.binary(binary);
    binary.registers.doubles = doubles;
    let module = compile_lane(&binary).map_err(|error| error.to_string())?;
    let mut hasher = DefaultHasher::new();
    wanted.hash(&mut hasher);
    let key = hasher.finish();
    shader_dump::dump(key, "lane", module.words_to_validate());
    if let Ok(cut) = module.cut() {
        shader_dump::dump(key, "lane-first", &cut.first);
        shader_dump::dump(key, "lane-second", &cut.second);
    }
    let reach = enabled().then(|| module.constant_reach().into_boxed_slice());
    Ok(Module {
        shader: module,
        key,
        reach,
    })
}

/// Both the shader and the reach must come from the same selection.
pub(crate) trait LaneModule {
    fn shader(&self) -> &DispatchModule;
    fn reach(&self) -> Option<&[(u32, u32)]>;

    fn known_dwords(&self, bindings: &[BoundMemory]) -> Vec<(u32, u32)> {
        let length = |(binding, end)| {
            let bound = bindings.iter().find(|it| it.binding == binding)?;
            let dwords = u32::try_from(bound.range.bytes / 4).unwrap_or(u32::MAX);
            Some((binding, dwords.min(end)))
        };
        let plan = self.reach();
        #[cfg(test)]
        VISITS.with(|counts| {
            let mut next = counts.get();
            next[usize::from(plan.is_some())] += 1;
            counts.set(next);
        });
        match plan {
            Some(reach) => reach.iter().copied().filter_map(length).collect(),
            None => self
                .shader()
                .constant_reach()
                .into_iter()
                .filter_map(length)
                .collect(),
        }
    }
}

impl LaneModule for Module {
    fn shader(&self) -> &DispatchModule {
        &self.shader
    }

    fn reach(&self) -> Option<&[(u32, u32)]> {
        self.reach.as_deref()
    }
}

/// Standalone lane runs have no reusable renderer entry.
impl LaneModule for DispatchModule {
    fn shader(&self) -> &DispatchModule {
        self
    }

    fn reach(&self) -> Option<&[(u32, u32)]> {
        None
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static VISITS: std::cell::Cell<[usize; 2]> = const { std::cell::Cell::new([0; 2]) };
}
