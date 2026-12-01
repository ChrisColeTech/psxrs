use crate::TranslateError;
use crate::flags::FROM_CPU;
use crate::lower::Lowered;
use crate::simd_operand::{source, vector_bytes, vector_register};
use iced_x86::Instruction;
pub fn lower(i: &Instruction, name: &str, vex: bool) -> Result<Option<Lowered>, TranslateError> {
    if matches!(name, "dpps" | "dppd") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_dot(c,{d},{},{},{},{},{n},{},{},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            if name == "dppd" { 8 } else { 4 },
            i.immediate8(),
            (vex && n == 16) as u8
        ))));
    }
    if name == "lddqu" {
        let d = vector_register(i.op0_register(), i.ip())?;
        let source = source(i, 1)?;
        let n = vector_bytes(i);
        let upper = if vex && n == 16 {
            format!("lx_vec_zero_upper(c,{d});")
        } else {
            String::new()
        };
        return Ok(Some(Lowered::Code(format!(
            "{{uint8_t q[32];lx_vec_get(c,{},{},{n},q);lx_vec_put(c,{d},0,{n},q);{upper}}}",
            source.register, source.address,
        ))));
    }
    if matches!(name, "addsubps" | "addsubpd") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_addsub(c,{d},{},{},{},{},{n},{},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            if name == "addsubpd" { 8 } else { 4 },
            (vex && n == 16) as u8
        ))));
    }
    if matches!(name, "paddsb" | "paddsw" | "psubsb" | "psubsw") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_adds(c,{d},{},{},{},{},{n},{},{},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            if name.ends_with('w') { 2 } else { 1 },
            name.starts_with("psub") as u8,
            (vex && n == 16) as u8
        ))));
    }
    if matches!(name, "perm2f128" | "perm2i128") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let a = source(i, 1)?;
        let b = source(i, 2)?;
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_perm2(c,{d},{},{},{},{},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            i.immediate8()
        ))));
    }
    if matches!(name, "paddusb" | "paddusw" | "psubusb" | "psubusw") {
        let d = vector_register(i.op0_register(), i.ip())?;
        let (a, b) = if vex {
            (source(i, 1)?, source(i, 2)?)
        } else {
            (source(i, 0)?, source(i, 1)?)
        };
        let n = vector_bytes(i);
        return Ok(Some(Lowered::Code(format!(
            "lx_vec_addus(c,{d},{},{},{},{},{n},{},{},{});",
            a.register,
            a.address,
            b.register,
            b.address,
            if name.ends_with('w') { 2 } else { 1 },
            name.starts_with("psub") as u8,
            (vex && n == 16) as u8
        ))));
    }
    if name == "phminposuw" {
        let d = vector_register(i.op0_register(), i.ip())?;
        let s = source(i, 1)?;
        return Ok(Some(Lowered::Code(format!(
            "lx_phminposuw(c,{d},{},{},{});",
            s.register, s.address, vex as u8
        ))));
    }
    if matches!(name, "pcmpestri" | "pcmpestrm" | "pcmpistri" | "pcmpistrm") {
        let a = source(i, 0)?;
        let b = source(i, 1)?;
        let explicit = name.starts_with("pcmpestr");
        let mask = name.ends_with('m');
        let la = if explicit {
            "((uint32_t)r0==0x80000000u?INT_MAX:(int32_t)r0)"
        } else {
            "INT_MIN"
        };
        let lb = if explicit {
            "((uint32_t)r2==0x80000000u?INT_MAX:(int32_t)r2)"
        } else {
            "INT_MIN"
        };
        let call = format!(
            "lx_pcmpstr(c,{},{},{},{},{la},{lb},{},{})",
            a.register,
            a.address,
            b.register,
            b.address,
            i.immediate8(),
            mask as u8
        );
        return Ok(Some(Lowered::Code(if mask {
            // The mask's register is XMM0, whose upper half the VEX form zeroes.
            let upper = if vex { "lx_vec_zero_upper(c,0);" } else { "" };
            format!("{call};{upper}{FROM_CPU}")
        } else {
            format!("r1=(uint32_t){call};{FROM_CPU}")
        })));
    }
    Ok(None)
}
