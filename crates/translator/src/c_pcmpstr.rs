//! `lx_pcmpstr` where the host has SSE4.2: the instruction itself, `pcmpistri`/`pcmpistrm`/
//! `pcmpestri`/`pcmpestrm`, with its four flags (CF, OF, SF, ZF) and its index or mask. The
//! generic `lx_pcmpstr_generic` (`c_remaining.rs`) compares every lane with every other, which
//! measured 3,218 ns for one `pcmpistri` of two full strings, where the instruction takes a few
//! nanoseconds: GTA VI's lifted `strchr` is one such instruction per 16 bytes (p10: a 3.5 s
//! stall of its loading screen). An intrinsic's immediate must be a constant, so every immediate
//! (seven bits; bit 7 is reserved and goes the generic way) is a case; each is written out here,
//! not as macros, because `psxrs_runtime.c` carries only the out-of-line functions' own text.
//! `tests/pcmpstr_oracle.rs` runs both against the host's instruction.

use std::fmt::Write;

/// One intrinsic of a form: `kind` is `i` (index), `m` (mask) or a flag (`c`, `o`, `s`, `z`);
/// the explicit-length forms take the two lengths.
fn intrinsic(kind: char, explicit: bool, imm: u32) -> String {
    match explicit {
        true => format!("_mm_cmpestr{kind}(x,la,y,lb,{imm})"),
        false => format!("_mm_cmpistr{kind}(x,y,{imm})"),
    }
}

/// One switch over the immediate: the index or the mask, then the four flags.
fn switch(mask: bool, explicit: bool) -> String {
    let (kind, target) = if mask {
        ('m', "mask_bits")
    } else {
        ('i', "index")
    };
    let mut out = String::from("switch(imm&0x7f){");
    for imm in 0..128 {
        let _ = write!(
            out,
            "case {imm}:{target}={};",
            intrinsic(kind, explicit, imm)
        );
        for (flag, name) in [('c', "cf"), ('o', "of"), ('s', "sf"), ('z', "zf")] {
            let _ = write!(out, "{name}={};", intrinsic(flag, explicit, imm));
        }
        out.push_str("break;");
    }
    out.push_str("default:break;}");
    out
}

/// The native `lx_pcmpstr` for `psxrs_runtime.c` (the generic body is there as
/// `lx_pcmpstr_generic`, `c_runtime.rs`), and one that forwards to it where there is no SSE4.2.
/// It is the runtime's text alone: the header, and so every lifted object's key, is as it was.
pub fn runtime() -> String {
    let mut out = String::from(
        "#if defined(LX_NATIVE_X86) && defined(__SSE4_2__)\n\
uint32_t lx_pcmpstr(Cpu*c,int ar,uint64_t aa,int br,uint64_t ba,int la,int lb,uint32_t imm,int mask){\n\
 if((la==INT_MIN)!=(lb==INT_MIN)||(imm&0x80))return lx_pcmpstr_generic(c,ar,aa,br,ba,la,lb,imm,mask);\n\
 uint8_t a[16],b[16];lx_vec_get(c,ar,aa,16,a);lx_vec_get(c,br,ba,16,b);__m128i x,y,mask_bits=_mm_setzero_si128();\n\
 memcpy(&x,a,16);memcpy(&y,b,16);int index=0,cf=0,of=0,sf=0,zf=0;\n",
    );
    for explicit in [false, true] {
        let test = if explicit { "else" } else { "if(la==INT_MIN)" };
        let _ = writeln!(
            out,
            " {test}{{if(mask){{{}}}else{{{}}}}}",
            switch(true, explicit),
            switch(false, explicit)
        );
    }
    out.push_str(
        " c->rflags=(c->rflags&~0x8d5ull)|(cf?1:0)|(of?0x800:0)|(sf?0x80:0)|(zf?0x40:0);\n\
 if(mask){uint8_t out[16];memcpy(out,&mask_bits,16);lx_vec_put(c,0,0,16,out);return 0;}\n\
 return (uint32_t)index;}\n\
#else\n\
uint32_t lx_pcmpstr(Cpu*c,int ar,uint64_t aa,int br,uint64_t ba,int la,int lb,uint32_t imm,int mask){\n\
 return lx_pcmpstr_generic(c,ar,aa,br,ba,la,lb,imm,mask);}\n\
#endif\n",
    );
    out
}
