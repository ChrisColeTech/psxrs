//! Guest memory accesses as functions of the module (`guest.rs` has their bodies): each
//! access is a call, not another copy of the page-table walk and the report, which keeps the
//! module small enough for a driver to compile in good time.

use rspirv::spirv::{FunctionControl, Op, Word};

use super::Emitter;
use super::core::spirv_error;
use super::guest::Address;
use crate::model::Error;

/// The atomics a guest access may make, each its own function.
const ATOMICS: [Op; 11] = [
    Op::AtomicExchange,
    Op::AtomicCompareExchange,
    Op::AtomicIAdd,
    Op::AtomicISub,
    Op::AtomicSMin,
    Op::AtomicUMin,
    Op::AtomicSMax,
    Op::AtomicUMax,
    Op::AtomicAnd,
    Op::AtomicOr,
    Op::AtomicXor,
];

/// The functions' ids.
#[derive(Default)]
pub(super) struct GuestCalls {
    load: Word,
    store: Word,
    atomics: Vec<(Op, Word)>,
}

impl Emitter<'_> {
    /// Begins a function of `result` taking `parameters`; answers it and its parameters.
    fn begin(&mut self, result: Word, parameters: &[Word]) -> Result<(Word, Vec<Word>), Error> {
        let kind = self.b.type_function(result, parameters.to_vec());
        let control = FunctionControl::DONT_INLINE;
        let function = self.b.begin_function(result, None, control, kind);
        let function = function.map_err(spirv_error)?;
        let mut words = Vec::new();
        for parameter in parameters {
            words.push(self.b.function_parameter(*parameter).map_err(spirv_error)?);
        }
        self.b.begin_block(None).map_err(spirv_error)?;
        Ok((function, words))
    }

    /// Emits every function; before `main`, since one function is written at a time.
    pub(super) fn guest_functions(&mut self) -> Result<(), Error> {
        let (word, truth, void) = (self.ty.u32, self.ty.bool, self.ty.void);
        let (load, at) = self.begin(word, &[word, word, truth])?;
        let value = self.load_inline((at[0], at[1]), at[2])?;
        self.b.ret_value(value).map_err(spirv_error)?;
        self.b.end_function().map_err(spirv_error)?;
        let (store, at) = self.begin(void, &[word, word, word, truth])?;
        self.store_inline((at[0], at[1]), at[2], at[3])?;
        self.b.ret().map_err(spirv_error)?;
        self.b.end_function().map_err(spirv_error)?;
        let mut atomics = Vec::new();
        for op in ATOMICS {
            let (function, at) = self.begin(word, &[word, word, word, word, truth])?;
            let compare = (op == Op::AtomicCompareExchange).then_some(at[3]);
            let old = self.atomic_inline(op, (at[0], at[1]), (at[2], compare), at[4])?;
            self.b.ret_value(old).map_err(spirv_error)?;
            self.b.end_function().map_err(spirv_error)?;
            atomics.push((op, function));
        }
        self.calls = GuestCalls {
            load,
            store,
            atomics,
        };
        Ok(())
    }

    fn call(&mut self, result: Word, function: Word, arguments: &[Word]) -> Result<Word, Error> {
        let called = self
            .b
            .function_call(result, None, function, arguments.to_vec());
        called.map_err(spirv_error)
    }

    /// The dword at `address` where `condition` holds, else 0.
    pub fn guest_load(&mut self, (low, high): Address, condition: Word) -> Result<Word, Error> {
        let (ty, function) = (self.ty.u32, self.calls.load);
        self.call(ty, function, &[low, high, condition])
    }

    /// Writes `value` at `address` where `condition` holds.
    pub fn guest_store(
        &mut self,
        (low, high): Address,
        value: Word,
        condition: Word,
    ) -> Result<(), Error> {
        let (ty, function) = (self.ty.void, self.calls.store);
        self.call(ty, function, &[low, high, value, condition])
            .map(|_| ())
    }

    /// An atomic `op` on the dword at `address` where `condition` holds; the old value there,
    /// else 0. `compare` is the comparand of a compare-exchange.
    pub fn guest_atomic(
        &mut self,
        op: Op,
        (low, high): Address,
        (value, compare): (Word, Option<Word>),
        condition: Word,
    ) -> Result<Word, Error> {
        let found = self.calls.atomics.iter().find(|(it, _)| *it == op);
        let Some(&(_, function)) = found else {
            return Err(self.refusal("an atomic with no function"));
        };
        let compare = compare.unwrap_or(value);
        let ty = self.ty.u32;
        self.call(ty, function, &[low, high, value, compare, condition])
    }
}
