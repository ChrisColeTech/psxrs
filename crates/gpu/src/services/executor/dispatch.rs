//! The compute dispatch packets: `DispatchDirect` carries its group counts; `DispatchIndirect`
//! reads them from guest memory. The program and its user data are in the registers when the
//! executor hands the dispatch to the renderer.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:866-874` (the direct body's
//! dimensions and initiator), `:1030-1040` (the indirect body's address), `liverpool.cpp:640-664`
//! (the direct dispatch).

use super::Executor;
use crate::model::Dispatch;

impl Executor {
    pub(super) fn dispatch(&mut self, body: &[u32]) -> Result<Dispatch, String> {
        let groups = match body {
            [x, y, z, ..] => [*x, *y, *z],
            _ => {
                return Err(format!(
                    "DispatchDirect has {} words, fewer than the three dimensions",
                    body.len()
                ));
            }
        };
        Ok(Dispatch { groups })
    }
}
