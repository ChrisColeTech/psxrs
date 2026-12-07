//! `lx_pcmpstr` against the host's own `pcmpistri`, `pcmpistrm`, `pcmpestri` and `pcmpestrm`:
//! its index or mask and its four flags, for every immediate (both forms), and the generic
//! fallback for the six immediates GTA VI uses (0, 8, 24, 56, 64, 120), over strings of every
//! edge: empty, 16 bytes with no NUL, a NUL at every position, equal and different. Opt-in with
//! the other oracles (`PSXRS_LIFT_PROBE`): it compiles the runtime header.

use std::fmt::Write;
use std::path::Path;
use std::process::Command;

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

/// The instruction for every immediate: the result and the four flags, then `flags`.
fn reference(explicit: bool, mask: bool) -> String {
    let name = format!(
        "reference_{}{}",
        if explicit { "e" } else { "i" },
        if mask { "m" } else { "i" }
    );
    let mut out = format!(
        "static void {name}(__m128i x,__m128i y,int la,int lb,uint32_t imm,uint32_t*result,int*flags){{\n int cf=0,of=0,sf=0,zf=0;__m128i m=_mm_setzero_si128();int i=0;(void)la;(void)lb;\n switch(imm&0x7f){{"
    );
    let kind = |k: char, imm: u32| match explicit {
        true => format!("_mm_cmpestr{k}(x,la,y,lb,{imm})"),
        false => format!("_mm_cmpistr{k}(x,y,{imm})"),
    };
    for imm in 0..128 {
        let result = if mask {
            format!("m={}", kind('m', imm))
        } else {
            format!("i={}", kind('i', imm))
        };
        let _ = write!(out, "case {imm}:{result};");
        for (k, v) in [('c', "cf"), ('o', "of"), ('s', "sf"), ('z', "zf")] {
            let _ = write!(out, "{v}={};", kind(k, imm));
        }
        out.push_str("break;");
    }
    out.push_str("}\n *flags=(cf?1:0)|(of?0x800:0)|(sf?0x80:0)|(zf?0x40:0);\n");
    out.push_str(if mask {
        " memcpy(result,&m,16);}\n"
    } else {
        " *result=(uint32_t)i;}\n"
    });
    out
}

fn fixture() -> String {
    let mut out = String::from(
        "#include \"psxrs_cpu.h\"\n#include <immintrin.h>\n#include <stdio.h>\n\
static uint32_t rnd(uint32_t*q){*q=*q*1664525u+1013904223u;return *q;}\n",
    );
    for (explicit, mask) in [(false, false), (false, true), (true, false), (true, true)] {
        out.push_str(&reference(explicit, mask));
    }
    out.push_str(
        r#"typedef uint32_t Fn(Cpu*,int,uint64_t,int,uint64_t,int,int,uint32_t,int);
uint32_t lx_pcmpstr_generic(Cpu*,int,uint64_t,int,uint64_t,int,int,uint32_t,int);
/* One string: `nul` is where its NUL is (16: none), the bytes before it letters from `base`. */
static void make(uint8_t*s,int nul,uint8_t base,uint32_t*q){for(int i=0;i<16;i++)s[i]=i<nul?(uint8_t)(base+i%5):(i==nul?0:(uint8_t)(1+rnd(q)%250));}
static int check(Fn*fn,const char*name,Cpu*c,const uint8_t*a,const uint8_t*b,int la,int lb,uint32_t imm,int mask){
 int explicit=la!=INT_MIN;memcpy(c->ymm[1].bytes,a,16);memcpy(c->ymm[2].bytes,b,16);memset(c->ymm[0].bytes,0xa5,16);
 __m128i x,y;memcpy(&x,a,16);memcpy(&y,b,16);uint32_t want[4]={0};int flags=0;
 if(!explicit&&!mask)reference_ii(x,y,la,lb,imm,want,&flags);else if(!explicit)reference_im(x,y,la,lb,imm,want,&flags);
 else if(!mask)reference_ei(x,y,la,lb,imm,want,&flags);else reference_em(x,y,la,lb,imm,want,&flags);
 c->rflags=0x2|0x4|0x10;uint32_t got=fn(c,1,0,2,0,la,lb,imm,mask);
 int got_flags=(int)(c->rflags&0x8d5);int bad=0;
 if(mask){if(memcmp(want,c->ymm[0].bytes,16))bad|=1;}else if(got!=want[0])bad|=2;
 if(got_flags!=flags)bad|=4;
 if(bad){printf("%s imm=%#x mask=%d la=%d lb=%d bad=%d a=",name,imm,mask,la,lb,bad);for(int i=0;i<16;i++)printf("%02x",a[i]);
  printf(" b=");for(int i=0;i<16;i++)printf("%02x",b[i]);printf(" want=%u/%#x got=%u/%#x\n",want[0],flags,got,got_flags);return 1;}
 return 0;}
int main(void){Cpu c={0};uint32_t seed=7;uint8_t a[16],b[16];static const uint32_t used[]={0,8,24,56,64,120};
 const int lens[]={0,1,2,7,8,9,15,16,17,-1,-8,-16,-17,INT_MAX};
 long checks=0;
 for(int na=0;na<=16;na++)for(int nb=0;nb<=16;nb++)for(int variant=0;variant<3;variant++){
  make(a,na,variant==0?'a':'x',&seed);make(b,nb,variant==2?'x':'a',&seed);
  for(uint32_t imm=0;imm<128;imm++)for(int mask=0;mask<2;mask++){
   if(check(lx_pcmpstr,"lx_pcmpstr",&c,a,b,INT_MIN,INT_MIN,imm,mask))return 1;checks++;}
  for(unsigned u=0;u<6;u++)for(int mask=0;mask<2;mask++){
   if(check(lx_pcmpstr_generic,"generic",&c,a,b,INT_MIN,INT_MIN,used[u],mask))return 2;checks++;}
  for(int i=0;i<14;i++)for(int j=0;j<14;j+=3){uint32_t imm=(uint32_t)((i+j)%128);for(int mask=0;mask<2;mask++){
   if(check(lx_pcmpstr,"lx_pcmpstr explicit",&c,a,b,lens[i],lens[j],imm,mask))return 3;checks++;}}}
 printf("pcmpstr=identical checks=%ld\n",checks);return 0;}
"#,
    );
    out
}

#[test]
fn pcmpstr_is_the_instruction() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() || !Path::new(CLANG).exists() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/l2-pcmpstr");
    std::fs::create_dir_all(&output).unwrap();
    // The package's own: the header the lifted code includes, and the runtime with the values.
    std::fs::write(
        output.join("psxrs_cpu.h"),
        translator::package_header().unwrap(),
    )
    .unwrap();
    let values = "const uint64_t lx_guest_base=0x100000000ull,lx_guest_bound=0x10000000ull;\n";
    let runtime = translator::package_runtime().unwrap() + values;
    std::fs::write(output.join("psxrs_runtime.c"), runtime).unwrap();
    std::fs::write(output.join("oracle.c"), fixture()).unwrap();
    let executable = output.join("oracle.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args(["-std=c11", "-O2", "-march=x86-64-v3", "-DLX_GUEST_LINKED"])
        .args(["oracle.c", "psxrs_runtime.c", "-o"])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(executable).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success() && stdout.contains("pcmpstr=identical"),
        "{stdout}"
    );
}
