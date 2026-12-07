//! How a refused dispatch program is worded for the shader track.

/// A program that doesn't compile: its address, hash, the reason, and the dispatch's user words
/// (the T#s are in the tables they point to).
pub(super) fn not_compiled((start, hash): (u64, u32), user_data: &[u32], reason: &str) -> String {
    let program = format!("at {start:#x} (hash {hash:08x}) doesn't compile: {reason}");
    format!("{program} (user words {user_data:08x?})")
}

#[cfg(test)]
#[path = "tests/program.rs"]
mod tests;
