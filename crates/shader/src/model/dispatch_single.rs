//! A store only one thread of the dispatch runs (GTA VI's `f54c712a`: thread 0 writes a
//! counter, `buffer_store_format_x v0, off, s[4:7], 0`, the other threads' lanes off by
//! `v_cmp_ne_u32 vcc, 0, v2; s_not_b64`). Every thread stores to the same place then, which
//! `check_stores` refuses; but not if the store's guard can only be true for one thread.
//!
//! The guard can only be true for one thread when it is false wherever a compare `X != c` is
//! true (`X == c` is the lane bit then), `X` is a sum of the thread's numbers that no two
//! threads share (`ThreadAddress::apart`, with no wrap), and `c` is one number for the
//! dispatch. With the compare taken as true (not equal) the guard must fold to false
//! (`masked_atoms.rs` `evaluate`).

use super::dispatch_levels::mark;
use super::dispatch_module::{DispatchModule, Threads};
use super::draw_values::DrawValues;
use super::masked_atoms::{Bit, evaluate};
use super::thread_address::ThreadAddresses;
use super::{Domain, ValueId, ValueKind};
use crate::constants::COMPARE_NOT_EQUAL;

const COMPARE_EQUAL: u8 = 0b010;

impl DispatchModule {
    /// Whether the guard `guard` is true for at most one thread of the dispatch.
    pub(super) fn single_thread(
        &self,
        guard: ValueId,
        values: &mut DrawValues<'_>,
        threads: &Threads,
    ) -> bool {
        let program = &self.shader.ir;
        for (index, value) in program.values.iter().enumerate() {
            let ValueKind::Compare {
                domain: Domain::Unsigned | Domain::Signed,
                mask,
                left,
                right,
            } = &value.kind
            else {
                continue;
            };
            // `X == c` is the compare false for a `!=`, true for an `==`.
            let equal_when = match *mask {
                COMPARE_NOT_EQUAL => false,
                COMPARE_EQUAL => true,
                _ => continue,
            };
            let node = ValueId(index as u32);
            let unequal = [(node, !equal_when)];
            if evaluate(program, &unequal)[guard.0 as usize] != Bit::No {
                continue;
            }
            let needed = mark(program, vec![*left, *right]);
            let Ok(addresses) = ThreadAddresses::new(program, &needed, values, threads.largest)
            else {
                continue;
            };
            let (Some(left), Some(right)) = (addresses.get(*left), addresses.get(*right)) else {
                continue;
            };
            let constant = |it: super::thread_address::ThreadAddress| it.factors == [0; 6];
            for (moving, fixed) in [(left, right), (right, left)] {
                let one_each = threads.last(moving).is_some() && moving.apart(threads.counts, 1);
                if constant(fixed) && !constant(moving) && one_each {
                    return true;
                }
            }
        }
        false
    }
}
