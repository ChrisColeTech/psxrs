//! Guest-visible return addresses for host-initiated lifted calls.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvocationKind {
    Callback,
    AtExit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GuestInvocation {
    pub kind: InvocationKind,
    pub target: u64,
    pub return_address: u64,
}

#[derive(Default)]
pub struct GuestInvocations {
    frames: Vec<GuestInvocation>,
}

impl GuestInvocations {
    pub fn push(&mut self, kind: InvocationKind, target: u64, return_address: u64) {
        self.frames.push(GuestInvocation {
            kind,
            target,
            return_address,
        });
    }

    pub fn pop(&mut self) -> Option<GuestInvocation> {
        self.frames.pop()
    }

    pub fn frames(&self) -> &[GuestInvocation] {
        &self.frames
    }
}
