//! A gfx7 draw's data share as one `Private` array per invocation (`translate/shared.rs`,
//! `backend/spirv/shared.rs`). A fragment shader has no `Workgroup` storage, and the console
//! keeps a draw's LDS per wave; the known use (`v1 = lane << 2`, `m0 = 0x10000`, no barrier)
//! is each lane's own scratch, written and read at that lane's address.
//!
//! A private array is only sound when no invocation reads another's dwords. The rule is the
//! same one `thread_private.rs` proves for a compute group's own memory: every access is at
//! `factor * lane + offset` over the device subgroup's lanes, with the offsets closer together
//! than `factor`, so two invocations' addresses cannot meet. The thread number is the pixel's
//! subgroup lane (`Input::SubgroupLane`). An access that may be another invocation's is
//! refused by name.

use std::collections::HashMap;

use super::thread_private::{Line, Lines};
use crate::constants::WAVE32_LANES;
use crate::model::{Program, ValueId};

/// How many dwords the private array must hold, when every access is the invocation's own.
pub(in crate::translate) fn draw_array(program: &Program, dwords: &[ValueId]) -> Option<u32> {
    let mut lines = Lines {
        program,
        group: i64::from(WAVE32_LANES),
        assumed: HashMap::new(),
        seen: HashMap::new(),
    };
    let found: Option<Vec<Line>> = dwords.iter().map(|id| lines.line(*id)).collect();
    let found = found?;
    let factor = found.first()?.0;
    if factor <= 0 || found.iter().any(|line| line.0 != factor) {
        return None;
    }
    let low = found.iter().map(|line| line.1).min()?;
    let high = found.iter().map(|line| line.1).max()?;
    if low < 0 || high - low >= factor {
        return None;
    }
    let last = factor * i64::from(WAVE32_LANES - 1) + high;
    u32::try_from(last + 1).ok()
}
