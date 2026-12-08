//! One compute dispatch as `DispatchDirect` states it. The program and the user data it reads
//! are in the registers when the executor hands it over; only the group counts come from the
//! packet.

/// The workgroups (or threads, when the initiator says so) a dispatch runs, one count per axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dispatch {
    pub groups: [u32; 3],
}
