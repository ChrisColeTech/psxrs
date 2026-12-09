//! The software binary64 as module functions: one body per operation, called by each
//! instruction. A body per instruction made the module too large for the device's compiler.

use rspirv::spirv::{FunctionControl, Word};

use super::Emitter;
use super::core::spirv_error;
use crate::model::Error;

#[derive(Default)]
pub(in crate::wave) struct Binary64Calls {
    pub add: Word,
    pub mul: Word,
    pub fma: Word,
    pub rcp: Word,
    pub cvt_i32: Word,
    pub cvt_u32: Word,
    pub cvt_f32: Word,
    pub to_f32: Word,
}

impl Emitter<'_> {
    fn begin_function(
        &mut self,
        result: Word,
        parameters: &[Word],
    ) -> Result<(Word, Vec<Word>), Error> {
        let kind = self.b.type_function(result, parameters.to_vec());
        let function = self
            .b
            .begin_function(result, None, FunctionControl::DONT_INLINE, kind)
            .map_err(spirv_error)?;
        let mut words = Vec::new();
        for parameter in parameters {
            words.push(self.b.function_parameter(*parameter).map_err(spirv_error)?);
        }
        self.b.begin_block(None).map_err(spirv_error)?;
        Ok((function, words))
    }

    fn end_value(&mut self, value: Word) -> Result<(), Error> {
        self.b.ret_value(value).map_err(spirv_error)?;
        self.b.end_function().map_err(spirv_error)
    }

    fn unary(
        &mut self,
        (result, parameter): (Word, Word),
        body: impl FnOnce(&mut Self, Word) -> Result<Word, Error>,
    ) -> Result<Word, Error> {
        let (function, at) = self.begin_function(result, &[parameter])?;
        let value = body(self, at[0])?;
        self.end_value(value)?;
        Ok(function)
    }

    pub(super) fn f64_call(
        &mut self,
        result: Word,
        function: Word,
        arguments: &[Word],
    ) -> Result<Word, Error> {
        self.b
            .function_call(result, None, function, arguments.to_vec())
            .map_err(spirv_error)
    }

    /// Emits the bodies the program uses, before `main`.
    pub(super) fn binary64_functions(&mut self) -> Result<(), Error> {
        let used = |names: &[&str]| {
            names
                .iter()
                .any(|name| self.facts.names.iter().any(|n| n == name))
        };
        let (u64_ty, u32_ty) = (self.ty.u64, self.ty.u32);
        let mut calls = Binary64Calls::default();
        if used(&["v_add_f64"]) {
            let (function, at) = self.begin_function(u64_ty, &[u64_ty, u64_ty])?;
            let value = self.add_f64(at[0], at[1])?;
            self.end_value(value)?;
            calls.add = function;
        }
        if used(&["v_mul_f64"]) {
            let (function, at) = self.begin_function(u64_ty, &[u64_ty, u64_ty])?;
            let value = self.mul_f64(at[0], at[1])?;
            self.end_value(value)?;
            calls.mul = function;
        }
        if used(&["v_fma_f64"]) {
            let (function, at) = self.begin_function(u64_ty, &[u64_ty, u64_ty, u64_ty])?;
            let value = self.fma_f64(at[0], at[1], at[2])?;
            self.end_value(value)?;
            calls.fma = function;
        }
        if used(&["v_rcp_f64"]) {
            calls.rcp = self.unary((u64_ty, u64_ty), |emitter, value| emitter.rcp_f64(value))?;
        }
        if used(&["v_cvt_f64_i32"]) {
            let (function, at) = self.begin_function(u64_ty, &[u32_ty])?;
            let value = self.cvt_f64_int(at[0], true)?;
            self.end_value(value)?;
            calls.cvt_i32 = function;
        }
        if used(&["v_cvt_f64_u32"]) {
            let (function, at) = self.begin_function(u64_ty, &[u32_ty])?;
            let value = self.cvt_f64_int(at[0], false)?;
            self.end_value(value)?;
            calls.cvt_u32 = function;
        }
        if used(&["v_cvt_f64_f32"]) {
            let (function, at) = self.begin_function(u64_ty, &[u32_ty])?;
            let value = self.cvt_f64_f32(at[0])?;
            self.end_value(value)?;
            calls.cvt_f32 = function;
        }
        if used(&["v_cvt_f32_f64"]) {
            calls.to_f32 = self.unary((u32_ty, u64_ty), |emitter, value| {
                emitter.cvt_f32_f64(value)
            })?;
        }
        self.f64calls = calls;
        Ok(())
    }
}
