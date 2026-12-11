//! VOP3's source modifiers (`abs` then `neg`, one bit per source). They act on every source
//! of the long form (Sea Islands ISA, VOP3 `ABS`/`NEG`): on a float operation as float
//! absolute value and negation, on a move or a select (`v_mov_b32`, `v_cndmask_b32`) on the
//! word's sign bit, whatever the word means (reference-matched: shadPS4
//! `frontend/translate/translate.cpp:489-502`, `vector_alu.cpp:569-579`, `905-907`; W-5,
//! docs/waves/S1.md).

use rspirv::spirv::{GLOp, Op, Word};

use super::Emitter;
use crate::model::Error;

const SIGN_BIT: u32 = 0x8000_0000;

impl Emitter<'_> {
    /// Source `index` as a float, with its VOP3 modifiers.
    pub fn float_source(&mut self, index: usize) -> Result<Word, Error> {
        let word = self.source(index)?;
        let mut value = self.float_of(word)?;
        let (absolute, negate, _, _) = self.modifiers();
        let ty = self.ty.f32;
        if absolute >> index & 1 != 0 {
            value = self.ext(GLOp::FAbs, ty, &[value])?;
        }
        if negate >> index & 1 != 0 {
            value = self.op(Op::FNegate, ty, &[value])?;
        }
        Ok(value)
    }

    /// Source `index` as a word, its VOP3 modifiers acting on the sign bit: what a move or a
    /// select reads.
    pub fn signed_word_source(&mut self, index: usize) -> Result<Word, Error> {
        let mut word = self.source(index)?;
        let (absolute, negate, _, _) = self.modifiers();
        if absolute >> index & 1 != 0 {
            let mask = self.u(!SIGN_BIT);
            word = self.uop(Op::BitwiseAnd, word, mask)?;
        }
        if negate >> index & 1 != 0 {
            let sign = self.u(SIGN_BIT);
            word = self.uop(Op::BitwiseXor, word, sign)?;
        }
        Ok(word)
    }
}
