//! Two-phase exception planning over explicit lifted guest frames.

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FrameAction {
    Cleanup(u64),
    Catch { type_id: u64, landing_pad: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameSite {
    pub start: u64,
    pub end: u64,
    pub actions: Vec<FrameAction>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuestFrame {
    pub owner: u64,
    pub pc: u64,
    pub return_address: u64,
    pub sites: Vec<FrameSite>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Handler {
    pub frame: usize,
    pub owner: u64,
    pub landing_pad: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnwindStep {
    Cleanup {
        owner: u64,
        landing_pad: u64,
    },
    Catch {
        owner: u64,
        landing_pad: u64,
        type_id: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UncaughtGuestException(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GuestException {
    pub object: u64,
    pub type_id: u64,
}

impl std::fmt::Display for UncaughtGuestException {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "uncaught_guest_exception_type_0x{:x}", self.0)
    }
}

impl std::error::Error for UncaughtGuestException {}

pub fn search(frames: &[GuestFrame], type_id: u64) -> Result<Handler, UncaughtGuestException> {
    search_before(frames, type_id, frames.len())
}

pub fn rethrow(
    frames: &[GuestFrame],
    type_id: u64,
    caught_frame: usize,
) -> Result<Handler, UncaughtGuestException> {
    search_before(frames, type_id, caught_frame)
}

pub fn cleanup(frames: &[GuestFrame], type_id: u64, handler: Handler) -> Vec<UnwindStep> {
    let mut steps = Vec::new();
    for frame in (handler.frame..frames.len()).rev() {
        if let Some(site) = active_site(&frames[frame]) {
            for action in &site.actions {
                if let FrameAction::Cleanup(landing_pad) = action {
                    steps.push(UnwindStep::Cleanup {
                        owner: frames[frame].owner,
                        landing_pad: *landing_pad,
                    });
                }
            }
        }
    }
    steps.push(UnwindStep::Catch {
        owner: handler.owner,
        landing_pad: handler.landing_pad,
        type_id,
    });
    steps
}

pub fn transfer(cpu: &mut crate::Cpu, exception: GuestException, step: UnwindStep) {
    let (owner, landing_pad, status) = match step {
        UnwindStep::Cleanup { owner, landing_pad } => (owner, landing_pad, 1),
        UnwindStep::Catch {
            owner, landing_pad, ..
        } => (owner, landing_pad, 2),
    };
    cpu.gpr[crate::Gpr::Rax as usize] = exception.object;
    cpu.gpr[crate::Gpr::Rdx as usize] = exception.type_id;
    cpu.resume_owner = owner;
    cpu.resume_pc = landing_pad;
    cpu.unwind_status = status;
}

fn search_before(
    frames: &[GuestFrame],
    type_id: u64,
    before: usize,
) -> Result<Handler, UncaughtGuestException> {
    for frame_index in (0..before).rev() {
        let frame = &frames[frame_index];
        let Some(site) = active_site(frame) else {
            continue;
        };
        for action in &site.actions {
            if let FrameAction::Catch {
                type_id: filter,
                landing_pad,
            } = action
                && (*filter == 0 || *filter == type_id)
            {
                return Ok(Handler {
                    frame: frame_index,
                    owner: frame.owner,
                    landing_pad: *landing_pad,
                });
            }
        }
    }
    Err(UncaughtGuestException(type_id))
}

fn active_site(frame: &GuestFrame) -> Option<&FrameSite> {
    frame
        .sites
        .iter()
        .find(|site| frame.pc >= site.start && frame.pc < site.end)
}
