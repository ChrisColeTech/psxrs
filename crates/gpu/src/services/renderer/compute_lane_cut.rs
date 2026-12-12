//! A cut lane module's dispatch (`shader::CutForms`, docs/waves/DEV6-FL.md): its first half,
//! then its second, over the same bindings and a group-memory buffer, recorded one after the
//! other into the run, so the second sees what the first wrote (`batch::between`).
//!
//! Only a dispatch of many groups is cut: the barriers' cost the cut removes is the large
//! dispatch's (the lighting kernel's 8,160 groups); a dispatch of a few groups pays for a
//! second dispatch and its copy and gains little. Nor one whose stored memory another of its
//! bindings also reaches: the second dispatch computes the first half's values again, which
//! must not read what either half writes. **Diagnostic, never for play:**
//! `PSXRS_DIAG_NO_CUT` set (to anything but `0`) runs every module whole, for an A/B.

use std::sync::OnceLock;

use ash::vk;
use os::sections::GuestSections;
use shader::{CutForms, DispatchModule};

use crate::model::Error;
use crate::services::platform::{LaneDispatch, LaneRan, LaneRange, WaveImages, WaveRunner};

/// The fewest groups a dispatch is cut for.
const CUT_GROUPS: u64 = 64;
const SWITCH: &str = "PSXRS_DIAG_NO_CUT";
/// Names a half's pipeline apart from the whole module's (`LaneDispatch::key`).
const HALF_KEYS: [u64; 2] = [0x6375_7431_0000_0000, 0x6375_7432_0000_0000];

/// The module's halves, when this dispatch is to be cut.
pub(crate) fn wanted(module: &DispatchModule, groups: [u32; 3]) -> Option<&CutForms> {
    static OFF: OnceLock<bool> = OnceLock::new();
    let off = *OFF.get_or_init(|| std::env::var(SWITCH).is_ok_and(|it| it != "0"));
    let many = groups.iter().map(|it| u64::from(*it)).product::<u64>() >= CUT_GROUPS;
    module.cut().ok().filter(|_| many && !off)
}

/// Whether a stored range meets another binding's.
fn stores_reached(ranges: &[LaneRange]) -> bool {
    let end = |range: &LaneRange| range.address + range.padded.unwrap_or(0).max(range.bytes);
    ranges.iter().filter(|it| it.stored).any(|stored| {
        let other = ranges.iter().filter(|it| it.binding != stored.binding);
        other
            .into_iter()
            .any(|it| it.address < end(stored) && stored.address < end(it))
    })
}

/// What to record for `lane`: itself, or its two halves with the group memory `group`.
pub(crate) fn halves<'a>(
    lane: LaneDispatch<'a>,
    module: &'a DispatchModule,
    group: Option<vk::Buffer>,
) -> Vec<LaneDispatch<'a>> {
    let cut = wanted(module, lane.groups).zip(group);
    let Some((cut, buffer)) = cut.filter(|_| !stores_reached(lane.ranges)) else {
        return vec![lane];
    };
    let spirv = [cut.first.as_slice(), cut.second.as_slice()];
    let half = |at: usize| LaneDispatch {
        key: lane.key ^ HALF_KEYS[at],
        spirv: spirv[at],
        group: Some((cut.binding, buffer)),
        ..lane
    };
    vec![half(0), half(1)]
}

/// Records each of `lanes` in turn. A second half the runner can't bind after its first has
/// run is a fault: the first half's effects can't be taken back for the wave model.
pub(crate) fn run(
    runner: &mut WaveRunner,
    lanes: &[LaneDispatch<'_>],
    sections: &dyn GuestSections,
    (images, samplers): WaveImages<'_, '_>,
    defer: bool,
) -> Result<Result<LaneRan, String>, Error> {
    let mut total: Option<LaneRan> = None;
    for lane in lanes {
        let ran = match runner.run_lane(lane, sections, (&mut *images, samplers), defer)? {
            Ok(ran) => ran,
            Err(text) if total.is_none() => return Ok(Err(text)),
            Err(text) => return Err(Error::Driver(format!("a cut's second half: {text}"))),
        };
        total = Some(match total {
            None => ran,
            Some(sum) => LaneRan {
                direct: sum.direct,
                copied: sum.copied,
                gpu: sum.gpu.zip(ran.gpu).map(|(a, b)| a + b),
            },
        });
    }
    total
        .ok_or_else(|| Error::Driver("a lane dispatch with nothing to record".into()))
        .map(Ok)
}
