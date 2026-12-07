//! Which user-data words a compile looked at. A compile is a function of its input; the user
//! words it takes the *values* of are the ones it asks for through `ShaderRegisters::words` (a
//! descriptor kept in user data itself) or a formatted store's `Program::requires`. Every other
//! user word is only a number the module reads at run time (`ValueKind::UserData`), so a draw
//! that differs in those only (a pointer, a constant's address) gets the same module. The
//! caller compares the words that were read (`UserReads::mask`) and nothing else.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{ShaderRegisters, WordPath};

/// A set of user-word indices (bit `n` is word `n`); clones of a binary share it, so a second
/// try's reads are in the first's.
#[derive(Clone, Debug, Default)]
pub struct UserReads(Arc<AtomicU64>);

/// Whatever was read, a binary is the same binary: this is a note about a compile, not input.
impl PartialEq for UserReads {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for UserReads {}

impl UserReads {
    /// Notes words `start..start + count` as read. Indices from 63 up are noted as 63, which
    /// makes a caller compare them all (the mask then says so: see `mask`).
    pub fn note(&self, start: usize, count: usize) {
        let bit = |index: usize| 1_u64 << index.min(63);
        let bits = (start..start.saturating_add(count.max(1))).fold(0, |all, it| all | bit(it));
        self.0.fetch_or(bits, Ordering::Relaxed);
    }

    /// The words read so far.
    pub fn mask(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
}

impl ShaderRegisters {
    /// `count` words at `location`: user data itself, or a table the caller supplied.
    pub fn words(&self, location: &WordPath, count: usize) -> Option<&[u32]> {
        if location.hops.is_empty() {
            let start = usize::from(location.register);
            self.user_reads.note(start, count);
            return self.user_sgprs.get(start..start + count);
        }
        self.tables.iter().find_map(|(first, words)| {
            let same_table = first.register == location.register
                && first.hops.split_last()?.1 == location.hops.split_last()?.1;
            let skip = location.hops.last()?.checked_sub(*first.hops.last()?)? as usize;
            words.get(skip..skip + count).filter(|_| same_table)
        })
    }
}
