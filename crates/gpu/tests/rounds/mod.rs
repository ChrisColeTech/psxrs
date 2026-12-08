//! The dispatch runner's rounds, with its refusal. `guest_rounds` is shared with the gpu library
//! (`services/gfx10/dispatch/guest_rounds.rs`); it reads its `super::program::refused` from the
//! test's own `program` here. Kept in a directory module (not inline) so the `#[path]`'s `..`
//! traversal resolves on hosts that follow it through the filesystem (docs/13 §0.1 item 7).

pub mod program {
    pub fn refused(reason: &str) -> gpu::model::Error {
        gpu::model::Error::Unsupported(format!("a gfx10 dispatch's program {reason}"))
    }
}

#[path = "../../src/services/gfx10/dispatch/guest_rounds.rs"]
pub mod guest_rounds;
