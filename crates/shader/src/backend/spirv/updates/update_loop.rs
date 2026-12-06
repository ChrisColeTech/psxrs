//! Atomics with no device instruction: increment and decrement with a limit, and float
//! minimum and maximum. Each is a compare-exchange loop: read the word, work out the new one,
//! and exchange it only if the word is still the one read; else again with the word found. The
//! update is atomic: it lands on one word no other atomic changed between its read and its
//! write. The rules are the console's (`TexelAtomic`); the float ones reference-matched from
//! rps5e `ps5gpu/src/shader/memory.rs:4217-4249`, in integer operations on the bits.

use rspirv::spirv::{LoopControl, Scope, Word};

use super::super::{Emitter, backend_error};
use crate::model::{Error, TexelAtomic};

const SIGN: u32 = 0x8000_0000;
const MAGNITUDE: u32 = 0x7fff_ffff;
const INFINITY: u32 = 0x7f80_0000;
const QUIET: u32 = 0x0040_0000;

/// A float word's NaN-ness, signaling NaN-ness, and its key: unsigned keys order as the floats
/// do, -0 below +0.
struct Classified {
    nan: Word,
    signaling: Word,
    key: Word,
}

impl Emitter<'_> {
    fn classify(&mut self, value: Word) -> Result<Classified, rspirv::dr::Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let constant = |this: &mut Self, bits| this.builder.constant_bit32(word, bits);
        let (magnitude, infinity) = (constant(self, MAGNITUDE), constant(self, INFINITY));
        let (quiet, sign, zero) = (
            constant(self, QUIET),
            constant(self, SIGN),
            constant(self, 0),
        );
        let b = &mut self.builder;
        let size = b.bitwise_and(word, None, value, magnitude)?;
        let nan = b.u_less_than(boolean, None, infinity, size)?;
        let quiet_bit = b.bitwise_and(word, None, value, quiet)?;
        let unquiet = b.i_equal(boolean, None, quiet_bit, zero)?;
        let signaling = b.logical_and(boolean, None, nan, unquiet)?;
        let sign_bit = b.bitwise_and(word, None, value, sign)?;
        let negative = b.i_not_equal(boolean, None, sign_bit, zero)?;
        let inverted = b.not(word, None, value)?;
        let flagged = b.bitwise_or(word, None, value, sign)?;
        let key = b.select(word, None, negative, inverted, flagged)?;
        Ok(Classified {
            nan,
            signaling,
            key,
        })
    }

    /// The float minimum or maximum of `old` and `data`.
    fn float_extreme(&mut self, old: Word, data: Word, max: bool) -> Result<Word, Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let quiet = self.builder.constant_bit32(word, QUIET);
        let (found, given) = (
            self.classify(old).map_err(backend_error)?,
            self.classify(data).map_err(backend_error)?,
        );
        let b = &mut self.builder;
        let better = match max {
            true => b.u_less_than(boolean, None, found.key, given.key),
            false => b.u_less_than(boolean, None, given.key, found.key),
        }
        .map_err(backend_error)?;
        let picked = (|| {
            let picked = b.select(word, None, better, data, old)?;
            let picked = b.select(word, None, found.nan, data, picked)?;
            let either = b.select(word, None, found.nan, data, old)?;
            let picked = b.select(word, None, given.nan, either, picked)?;
            let old_quieted = b.bitwise_or(word, None, old, quiet)?;
            let picked = b.select(word, None, found.signaling, old_quieted, picked)?;
            let data_quieted = b.bitwise_or(word, None, data, quiet)?;
            b.select(word, None, given.signaling, data_quieted, picked)
        })();
        picked.map_err(backend_error)
    }

    /// The word `op` makes of `old` and `data`.
    fn next_word(&mut self, op: TexelAtomic, old: Word, data: Word) -> Result<Word, Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let (zero, one) = (
            self.builder.constant_bit32(word, 0),
            self.builder.constant_bit32(word, 1),
        );
        let b = &mut self.builder;
        let next = match op {
            TexelAtomic::Increment => (|| {
                let reached = b.u_greater_than_equal(boolean, None, old, data)?;
                let up = b.i_add(word, None, old, one)?;
                b.select(word, None, reached, zero, up)
            })(),
            TexelAtomic::Decrement => (|| {
                let empty = b.i_equal(boolean, None, old, zero)?;
                let above = b.u_greater_than(boolean, None, old, data)?;
                let wraps = b.logical_or(boolean, None, empty, above)?;
                let down = b.i_sub(word, None, old, one)?;
                b.select(word, None, wraps, data, down)
            })(),
            TexelAtomic::FloatMin => return self.float_extreme(old, data, false),
            TexelAtomic::FloatMax => return self.float_extreme(old, data, true),
            other => return Err(Error::Spirv(format!("{other:?} has its own instruction"))),
        };
        next.map_err(backend_error)
    }

    /// `op` on the word at `pointer` as a compare-exchange loop (the module's doc). Answers
    /// the word it found.
    pub(super) fn exchange_loop(
        &mut self,
        op: TexelAtomic,
        pointer: Word,
        data: Word,
    ) -> Result<Word, Error> {
        let (word, boolean) = (self.types.word, self.boolean());
        let scope = self.builder.constant_bit32(word, Scope::Device as u32);
        let relaxed = self.builder.constant_bit32(word, 0);
        let first = (self.builder)
            .atomic_load(word, None, pointer, scope, relaxed)
            .map_err(backend_error)?;
        let entry = self.current_label()?;
        let [header, body, again, merge, found] = [(); 5].map(|_| self.builder.id());
        self.builder.branch(header).map_err(backend_error)?;
        self.builder
            .begin_block(Some(header))
            .map_err(backend_error)?;
        let pairs = [(first, entry), (found, again)];
        let old = (self.builder.phi(word, None, pairs)).map_err(backend_error)?;
        (self.builder.loop_merge(merge, again, LoopControl::NONE, [])).map_err(backend_error)?;
        self.builder.branch(body).map_err(backend_error)?;
        self.builder
            .begin_block(Some(body))
            .map_err(backend_error)?;
        let next = self.next_word(op, old, data)?;
        let b = &mut self.builder;
        let exchanged = (|| {
            b.atomic_compare_exchange(
                word,
                Some(found),
                pointer,
                scope,
                relaxed,
                relaxed,
                next,
                old,
            )?;
            let landed = b.i_equal(boolean, None, found, old)?;
            b.branch_conditional(landed, merge, again, [])?;
            b.begin_block(Some(again))?;
            b.branch(header)?;
            b.begin_block(Some(merge))
        })();
        exchanged.map_err(backend_error)?;
        Ok(old)
    }
}
