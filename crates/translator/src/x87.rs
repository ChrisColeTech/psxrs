use iced_x86::{Instruction, OpKind, Register};

use crate::TranslateError;
use crate::lower::{Lowered, write};
use crate::operand::effective_address;

pub fn lower(i: &Instruction) -> Result<Option<Lowered>, TranslateError> {
    let name = format!("{:?}", i.mnemonic()).to_ascii_lowercase();
    let code = match name.as_str() {
        "fld" | "fild" => load(i, name == "fild")?,
        "fld1" => "lx_x87_push(c,1.0L);".into(),
        "fldz" => "lx_x87_push(c,0.0L);".into(),
        "fldpi" => "lx_x87_push(c,3.141592653589793238462643383279502884L);".into(),
        "fldl2e" => "lx_x87_push(c,1.442695040888963407359924681001892137L);".into(),
        "fldl2t" => "lx_x87_push(c,3.321928094887362347870319429489390176L);".into(),
        "fldlg2" => "lx_x87_push(c,0.301029995663981195213738894724493027L);".into(),
        "fldln2" => "lx_x87_push(c,0.693147180559945309417232121458176568L);".into(),
        "fst" | "fstp" | "fist" | "fistp" | "fisttp" => store(i, &name)?,
        "fadd" | "faddp" | "fiadd" => arithmetic(i, "LX_XADD", &name)?,
        "fmul" | "fmulp" | "fimul" => arithmetic(i, "LX_XMUL", &name)?,
        "fsub" | "fsubp" | "fisub" => arithmetic(i, "LX_XSUB", &name)?,
        "fsubr" | "fsubrp" | "fisubr" => arithmetic(i, "LX_XSUBR", &name)?,
        "fdiv" | "fdivp" | "fidiv" => arithmetic(i, "LX_XDIV", &name)?,
        "fdivr" | "fdivrp" | "fidivr" => arithmetic(i, "LX_XDIVR", &name)?,
        "fcom" | "fcomp" | "fucom" | "fucomp" | "fcomi" | "fcomip" | "fucomi" | "fucomip" => {
            compare(i, &name)?
        }
        "fcompp" | "fucompp" => {
            "lx_x87_compare(c,lx_x87_get(c,0),lx_x87_get(c,1),0,1);lx_x87_pop(c);".into()
        }
        "fxch" => {
            let s = st_operand(i, 0).unwrap_or(1);
            format!(
                "{{long double q=lx_x87_get(c,0);lx_x87_set(c,0,lx_x87_get(c,{s}));lx_x87_set(c,{s},q);}}"
            )
        }
        "fchs" => "lx_x87_set(c,0,-lx_x87_get(c,0));".into(),
        "fabs" => "lx_x87_set(c,0,fabsl(lx_x87_get(c,0)));".into(),
        "fsqrt" => "lx_x87_set(c,0,sqrtl(lx_x87_get(c,0)));".into(),
        "frndint" => "{long double q=lx_x87_get(c,0);switch((c->x87.control>>10)&3){case 1:q=floorl(q);break;case 2:q=ceill(q);break;case 3:q=truncl(q);break;default:q=nearbyintl(q);}lx_x87_set(c,0,q);}".into(),
        "fscale" => "lx_x87_set(c,0,scalbnl(lx_x87_get(c,0),(int)truncl(lx_x87_get(c,1))));".into(),
        "fsincos" => {
            "{long double s,q;sincosl(lx_x87_get(c,0),&s,&q);lx_x87_push(c,s);lx_x87_set(c,0,q);}".into()
        }
        "fprem" | "fprem1" => partial_remainder(name == "fprem1"),
        "fnsave" | "fsave" => format!("lx_x87_state(c,{},0);", effective_address(i)?),
        "frstor" => format!("lx_x87_state(c,{},1);", effective_address(i)?),
        "fxtract" => "{long double x=lx_x87_get(c,0);int e;long double s=frexpl(x,&e)*2;lx_x87_set(c,0,s);lx_x87_push(c,(long double)(e-1));}".into(),
        "fcmovb"|"fcmove"|"fcmovbe"|"fcmovu"|"fcmovnb"|"fcmovne"|"fcmovnbe"|"fcmovnu" => fcmov(i,&name)?,
        "fldenv" => format!("lx_x87_env(c,{},1);",effective_address(i)?),
        "fnstenv"|"fstenv" => format!("lx_x87_env(c,{},0);c->x87.control|=0x3f;",effective_address(i)?),
        "fxsave"|"fxsave64" => format!("lx_fxstate(c,{},0);",effective_address(i)?),
        "fxrstor"|"fxrstor64" => format!("lx_fxstate(c,{},1);",effective_address(i)?),
        "fldcw" => format!(
            "c->x87.control=(uint16_t)lx_load(c,{},2);",
            effective_address(i)?
        ),
        "fnstcw" | "fstcw" => format!("lx_store(c,{},2,c->x87.control);", effective_address(i)?),
        "fnstsw" | "fstsw" => status(i)?,
        "fnclex" | "fclex" => "c->x87.status&=0x7f00;".into(),
        "finit" | "fninit" => "c->x87.control=0x37f;c->x87.status=0;c->x87.tag=0xffff;".into(),
        "emms" => "lx_emms(c);".into(),
        _ => return Ok(None),
    };
    Ok(Some(Lowered::Code(code)))
}

fn load(i: &Instruction, integer: bool) -> Result<String, TranslateError> {
    if let Some(st) = st_operand(i, 0) {
        Ok(format!("lx_x87_push(c,lx_x87_get(c,{st}));"))
    } else {
        Ok(format!(
            "lx_x87_push(c,lx_x87_load(c,{},{},{}));",
            effective_address(i)?,
            memory_size(i),
            integer as u8
        ))
    }
}

fn store(i: &Instruction, name: &str) -> Result<String, TranslateError> {
    let pop = name.ends_with('p') || name == "fisttp";
    if let Some(st) = st_operand(i, 0) {
        Ok(format!(
            "lx_x87_set(c,{st},lx_x87_get(c,0));{}",
            if pop { "lx_x87_pop(c);" } else { "" }
        ))
    } else {
        Ok(format!(
            "lx_x87_store(c,{},{},{},{},{});",
            effective_address(i)?,
            memory_size(i),
            name.starts_with("fi") as u8,
            (name == "fisttp") as u8,
            pop as u8
        ))
    }
}

fn arithmetic(i: &Instruction, op: &str, name: &str) -> Result<String, TranslateError> {
    let pop = name.ends_with('p');
    if i.op_count() > 0 && i.op0_kind() == OpKind::Memory {
        let integer = name.starts_with("fi");
        return Ok(format!(
            "lx_x87_set(c,0,lx_x87_calc(c,{op},lx_x87_get(c,0),lx_x87_load(c,{},{},{})));",
            effective_address(i)?,
            memory_size(i),
            integer as u8
        ));
    }
    let d = st_operand(i, 0).unwrap_or(if pop { 1 } else { 0 });
    let s = st_operand(i, 1).unwrap_or(if d == 0 { 1 } else { 0 });
    Ok(format!("lx_x87_arith(c,{op},{d},{s},{});", pop as u8))
}

fn compare(i: &Instruction, name: &str) -> Result<String, TranslateError> {
    let flags = name.contains('i');
    let pop = name.ends_with('p');
    let rhs = if i.op_count() > 0 && i.op0_kind() == OpKind::Memory {
        format!(
            "lx_x87_load(c,{},{},0)",
            effective_address(i)?,
            memory_size(i)
        )
    } else {
        format!("lx_x87_get(c,{})", st_operand(i, 0).unwrap_or(1))
    };
    Ok(format!(
        "lx_x87_compare(c,lx_x87_get(c,0),{rhs},{},{});{}",
        flags as u8,
        pop as u8,
        if flags {
            "F.old=c->rflags;F.defined=0;"
        } else {
            ""
        },
    ))
}

fn status(i: &Instruction) -> Result<String, TranslateError> {
    if i.op0_kind() == OpKind::Register {
        write(i, 0, "c->x87.status", 16)
    } else {
        Ok(format!(
            "lx_store(c,{},2,c->x87.status);",
            effective_address(i)?
        ))
    }
}

/// FPREM (truncating) and FPREM1 (round-to-nearest) partial remainders: ST0 = ST0 - Q*ST1 with
/// the three low quotient bits in C0/C3/C1 and C2 clear (the reduction is always complete here).
fn partial_remainder(rounded: bool) -> String {
    let remainder = if rounded { "remainderl" } else { "fmodl" };
    format!(
        "{{long double a=lx_x87_get(c,0),b=lx_x87_get(c,1);\
          long double r={remainder}(a,b);int64_t q=lrintl(a/b);\
          c->x87.status&=~0x4700ull;c->x87.status|=(uint16_t)((q&1)?0x0100:0);\
          c->x87.status|=(uint16_t)(((q>>1)&1)?0x4000:0);\
          c->x87.status|=(uint16_t)(((q>>2)&1)?0x0200:0);lx_x87_set(c,0,r);}}"
    )
}
fn fcmov(i: &Instruction, name: &str) -> Result<String, TranslateError> {
    let s = st_operand(i, 0).unwrap_or(1);
    let cc = match name {
        "fcmovb" => "LX_B",
        "fcmove" => "LX_E",
        "fcmovbe" => "LX_BE",
        "fcmovu" => "LX_P",
        "fcmovnb" => "LX_AE",
        "fcmovne" => "LX_NE",
        "fcmovnbe" => "LX_A",
        "fcmovnu" => "LX_NP",
        _ => return Err(TranslateError::new(i.ip(), "x87_condition", name)),
    };
    Ok(format!(
        "if(lx_cond(&F,{cc}))lx_x87_set(c,0,lx_x87_get(c,{s}));"
    ))
}

fn st_operand(i: &Instruction, operand: u32) -> Option<u32> {
    let register = i.op_register(operand);
    if register >= Register::ST0 && register <= Register::ST7 {
        Some(register as u32 - Register::ST0 as u32)
    } else {
        None
    }
}

fn memory_size(i: &Instruction) -> usize {
    i.memory_size().size()
}
