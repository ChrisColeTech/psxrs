//! The crypto extensions: AES-NI and VAES (`aesenc`, `aesenclast`, `aesdec`, `aesdeclast`,
//! `aesimc`, `aeskeygenassist`), `pclmulqdq`/`vpclmulqdq`, and SHA-NI (`sha1rnds4`, `sha1nexte`,
//! `sha1msg1`, `sha1msg2`, `sha256rnds2`, `sha256msg1`, `sha256msg2`). The work is in the
//! runtime helpers of `c_crypto.rs`; this file reads the operand forms.

use iced_x86::Instruction;

use crate::TranslateError;
use crate::lower::Lowered;
use crate::simd_operand::{Source, source, vector_bytes, vector_register};

pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    let code = match name {
        "aesenc" | "aesenclast" | "aesdec" | "aesdeclast" => {
            let (d, a, b, n) = three(i, vex)?;
            format!(
                "lx_vec_aes(c,{d},{},{},{},{},{n},{},{},{});",
                a.register,
                a.address,
                b.register,
                b.address,
                name.starts_with("aesdec") as u8,
                name.ends_with("last") as u8,
                (vex && n == 16) as u8
            )
        }
        "aesimc" => {
            let d = vector_register(i.op0_register(), i.ip())?;
            let s = source(i, 1)?;
            format!(
                "lx_vec_aesimc(c,{d},{},{},{});",
                s.register, s.address, vex as u8
            )
        }
        "aeskeygenassist" => {
            let d = vector_register(i.op0_register(), i.ip())?;
            let s = source(i, 1)?;
            format!(
                "lx_vec_aeskeygen(c,{d},{},{},{},{});",
                s.register,
                s.address,
                i.immediate8(),
                vex as u8
            )
        }
        "pclmulqdq" => {
            let (d, a, b, n) = three(i, vex)?;
            format!(
                "lx_vec_clmul(c,{d},{},{},{},{},{n},{},{});",
                a.register,
                a.address,
                b.register,
                b.address,
                i.immediate8(),
                (vex && n == 16) as u8
            )
        }
        "sha1rnds4" => {
            let (d, s) = two(i)?;
            format!(
                "lx_vec_sha1rnds4(c,{d},{},{},{});",
                s.register,
                s.address,
                i.immediate8()
            )
        }
        "sha1nexte" => {
            let (d, s) = two(i)?;
            format!("lx_vec_sha1nexte(c,{d},{},{});", s.register, s.address)
        }
        "sha1msg1" | "sha1msg2" => {
            let (d, s) = two(i)?;
            format!(
                "lx_vec_sha1msg(c,{d},{},{},{});",
                s.register,
                s.address,
                name.ends_with('2') as u8
            )
        }
        "sha256rnds2" => {
            let (d, s) = two(i)?;
            format!("lx_vec_sha256rnds2(c,{d},{},{});", s.register, s.address)
        }
        "sha256msg1" | "sha256msg2" => {
            let (d, s) = two(i)?;
            format!(
                "lx_vec_sha256msg(c,{d},{},{},{});",
                s.register,
                s.address,
                name.ends_with('2') as u8
            )
        }
        _ => return Ok(None),
    };
    Ok(Some(Lowered::Code(code)))
}

/// Destination, first and second source and the vector width: `op xmm1, xmm2/m128` reads its
/// destination as the first source; the VEX form names all three.
fn three(i: &Instruction, vex: bool) -> Result<(i32, Source, Source, u32), TranslateError> {
    let d = vector_register(i.op0_register(), i.ip())?;
    let (a, b) = if vex {
        (source(i, 1)?, source(i, 2)?)
    } else {
        (source(i, 0)?, source(i, 1)?)
    };
    Ok((d, a, b, vector_bytes(i)))
}

/// The SHA forms: a destination that is also the first source, and one source.
fn two(i: &Instruction) -> Result<(i32, Source), TranslateError> {
    Ok((vector_register(i.op0_register(), i.ip())?, source(i, 1)?))
}
