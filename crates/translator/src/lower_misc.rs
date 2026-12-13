use iced_x86::{Instruction, Mnemonic, Register};

use crate::TranslateError;
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    let code = match i.mnemonic() {
        Mnemonic::Nop | Mnemonic::Prefetchnta | Mnemonic::Prefetcht0 => String::new(),
        Mnemonic::Pause => "lx_pause();".to_owned(),
        Mnemonic::Mfence | Mnemonic::Lfence | Mnemonic::Sfence => {
            "__atomic_thread_fence(__ATOMIC_SEQ_CST);".to_owned()
        }
        Mnemonic::Clc => flag("&~LX_CF"),
        Mnemonic::Stc => flag("|LX_CF"),
        Mnemonic::Cmc => flag("^LX_CF"),
        Mnemonic::Cld => flag("&~0x400ull"),
        Mnemonic::Std => flag("|0x400ull"),
        Mnemonic::Cdq => "r2=(r0&0x80000000ull)?0xffffffffull:0;".to_owned(),
        Mnemonic::Cqo => "r2=(r0>>63)?UINT64_MAX:0;".to_owned(),
        Mnemonic::Cwd => "r2=(r2&~0xffffull)|((r0&0x8000)?0xffff:0);".to_owned(),
        Mnemonic::Cwde => "r0=(uint32_t)(int32_t)(int16_t)r0;".to_owned(),
        Mnemonic::Cdqe => "r0=(uint64_t)(int64_t)(int32_t)(uint32_t)r0;".to_owned(),
        Mnemonic::Lahf => {
            "{uint64_t q=lx_materialize(&F);r0=(r0&~0xff00ull)|(((q&0xd5)|2)<<8);}".to_owned()
        }
        Mnemonic::Sahf => {
            "F.old=(lx_materialize(&F)&~0xd5ull)|((r0>>8)&0xd5);F.defined=0;".to_owned()
        }
        Mnemonic::Xlatb => "r0=(r0&~0xffull)|lx_load(c,r3+(r0&0xff),1);".to_owned(),
        Mnemonic::Sldt | Mnemonic::Str => store_zero(i)?,
        Mnemonic::Bswap => swap(i)?,
        Mnemonic::Movbe => movbe(i)?,
        Mnemonic::Crc32 => crc32(i)?,
        Mnemonic::Pushfq => "r4-=8;lx_store(c,r4,8,lx_materialize(&F));".to_owned(),
        Mnemonic::Popfq => "F.old=lx_load(c,r4,8)|2;F.defined=0;r4+=8;".to_owned(),
        Mnemonic::Rdtsc => "{uint64_t q=lx_tsc();r0=(uint32_t)q;r2=(uint32_t)(q>>32);}".to_owned(),
        // The host's counter and its processor id (IA32_TSC_AUX) in ecx, as the native backend
        // reads executing the same instruction: `lx_tsc` and `lx_tsc_aux`, defined by the header
        // on x86 or the runner elsewhere (docs/13 §2.2 item 1).
        Mnemonic::Rdtscp => {
            "{uint64_t q=lx_tsc();r0=(uint32_t)q;r2=(uint32_t)(q>>32);r1=lx_tsc_aux();}".to_owned()
        }
        Mnemonic::Wait => String::new(),
        Mnemonic::Leave => "r4=r5;{uint64_t q=lx_load(c,r4,8);r4+=8;r5=q;}".to_owned(),
        Mnemonic::Enter => enter(i),
        Mnemonic::Cpuid => {
            "{uint32_t q[4];lx_cpuid((uint32_t)r0,(uint32_t)r1,q);r0=q[0];r3=q[1];r1=q[2];r2=q[3];}"
                .to_owned()
        }
        _ => return Ok(trap(i)),
    };
    // Pure guest waits can loop without making an import. At a clock read or
    // spin hint no host lock is held by the instruction and no write is pending.
    if matches!(
        i.mnemonic(),
        Mnemonic::Rdtsc | Mnemonic::Rdtscp | Mnemonic::Pause
    ) {
        return Ok(Lowered::Code(format!("if(lx_cancel_poll(c))return;{code}")));
    }
    Ok(Lowered::Code(code))
}

pub fn has_segment_register(i: &Instruction) -> bool {
    (0..i.op_count()).any(|operand| {
        matches!(
            i.op_register(operand),
            Register::CS | Register::SS | Register::DS | Register::ES | Register::FS | Register::GS
        )
    })
}

/// `mov r/m, cs|ss|ds|es` reads the selector the process runs with: the lifted code runs in this
/// host process, so it stores the host's own selector, exactly what the native backend executes
/// (getcontext saves CS and SS this way). Loading a segment register and FS/GS stay traps.
pub fn segment_trap(i: &Instruction) -> Result<Lowered, TranslateError> {
    let index = match i.op_register(1) {
        Register::ES => 0,
        Register::CS => 1,
        Register::SS => 2,
        Register::DS => 3,
        _ => return Ok(trap(i)),
    };
    let width = width(i, 0);
    Ok(Lowered::Code(write(
        i,
        0,
        &format!("lx_segment_selector({index})"),
        width,
    )?))
}

fn flag(operation: &str) -> String {
    format!("F.old=lx_materialize(&F){operation};F.defined=0;")
}

/// SLDT and STR in a 64-bit process store a 16-bit selector; the host runs one flat user
/// selector set, so the stored selector is zero.
fn store_zero(i: &Instruction) -> Result<String, TranslateError> {
    write(i, 0, "0", 16)
}

fn swap(i: &Instruction) -> Result<String, TranslateError> {
    let w = width(i, 0);
    let value = read(i, 0)?;
    let expression = if w == 64 {
        "__builtin_bswap64(v)"
    } else if w == 16 {
        "((v>>8)|(v<<8))"
    } else {
        "__builtin_bswap32(v)"
    };
    let store = write(i, 0, expression, w)?;
    Ok(format!("{{uint64_t v={value};{store}}}"))
}

fn movbe(i: &Instruction) -> Result<String, TranslateError> {
    let w = width(i, 0);
    let value = read(i, 1)?;
    let expression = if w == 64 {
        "__builtin_bswap64(v)"
    } else if w == 16 {
        "((v>>8)|(v<<8))"
    } else {
        "__builtin_bswap32(v)"
    };
    let store = write(i, 0, expression, w)?;
    Ok(format!("{{uint64_t v={value};{store}}}"))
}

/// SSE4.2 `CRC32`: the destination's low 32 bits accumulate the source's bytes, low byte first,
/// through CRC-32C (reflected polynomial 0x82F63B78, no inversion); the result is zero-extended
/// into a 64-bit destination (Intel SDM Vol. 2, CRC32).
fn crc32(i: &Instruction) -> Result<String, TranslateError> {
    let bytes = width(i, 1) / 8;
    let value = read(i, 1)?;
    let accumulator = read(i, 0)?;
    let store = write(i, 0, "(uint64_t)q", width(i, 0))?;
    Ok(format!(
        "{{uint64_t v={value};uint32_t q=(uint32_t)({accumulator});for(uint32_t k=0;k<{bytes};k++)\
         {{q^=(uint8_t)(v>>(k*8));for(int b=0;b<8;b++)q=(q>>1)^(0x82F63B78u&(0u-(q&1u)));}}{store}}}"
    ))
}

fn enter(i: &Instruction) -> String {
    format!(
        "{{uint64_t p=r5;r4-=8;lx_store(c,r4,8,p);uint64_t f=r4;uint32_t n={};for(uint32_t j=1;j<n;j++){{p-=8;r4-=8;lx_store(c,r4,8,lx_load(c,p,8));}}if(n){{r4-=8;lx_store(c,r4,8,f);}}r5=f;r4-={}ull;}}",
        i.immediate8_2nd() & 31,
        i.immediate16(),
    )
}

/// The stop for an instruction the lifted program cannot run.
pub fn trap(i: &Instruction) -> Lowered {
    let ip = i.ip();
    Lowered::Stop(format!("lx_unsupported(c,0x{ip:x}ull,4);return;"))
}
