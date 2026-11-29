use std::path::Path;
use std::process::Command;

const CLANG: &str = r"D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw\bin\clang.exe";

#[test]
fn release_scalar_128_256_microbench() {
    if std::env::var_os("PSXRS_L2_BENCH").is_none() {
        return;
    }
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/l2-benchmark");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("psxrs_cpu.h"), translator::runtime_header()).unwrap();
    std::fs::write(output.join("bench.c"), fixture()).unwrap();
    let executable = output.join("bench.exe");
    let compile = Command::new(CLANG)
        .current_dir(&output)
        .args([
            "-std=c11",
            "-O2",
            "-fno-vectorize",
            "-fno-slp-vectorize",
            "bench.c",
            "-o",
        ])
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(executable).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("checksums=consumed"), "{stdout}");
    assert!(
        stdout.contains("scalar_ns_per_guest_instruction="),
        "{stdout}"
    );
    assert!(
        stdout.contains("simd128_ns_per_guest_instruction="),
        "{stdout}"
    );
    assert!(
        stdout.contains("simd256_ns_per_guest_instruction="),
        "{stdout}"
    );
    print!("{stdout}");
}

fn fixture() -> &'static str {
    r#"#include "psxrs_cpu.h"
#include <stdio.h>
#include <windows.h>
typedef struct Sample{double ns;uint64_t sum;}Sample;static volatile uint64_t consumed;
__declspec(noinline) static Sample run(int width){Cpu c={0};c.mxcsr=0x1f80;uint64_t state=7,sum=0;
  for(int i=0;i<32;i++)c.ymm[0].bytes[i]=(uint8_t)(i+1),c.ymm[1].bytes[i]=(uint8_t)(33-i);
  LARGE_INTEGER hz,a,b;QueryPerformanceFrequency(&hz);QueryPerformanceCounter(&a);
  for(unsigned i=0;i<2000000;i++){state=state*0x9e3779b97f4a7c15ull+0xd1b54a32d192ed03ull;
    float x=(float)(int32_t)state,y=(float)(int32_t)(state>>32);if(width==4){float z=lx_fp32(&c,LX_VADD,x,y);memcpy(&sum,&z,4);}
    else{memcpy(c.ymm[0].bytes,&x,4);memcpy(c.ymm[1].bytes,&y,4);lx_vec_fp(&c,LX_VADD,0,0,0,1,0,width,4,0,width==16);
      uint64_t q;memcpy(&q,c.ymm[0].bytes+(i&(width-8)),8);sum^=q;}sum^=state;}
  QueryPerformanceCounter(&b);consumed^=sum;Sample s={(double)(b.QuadPart-a.QuadPart)*1e9/hz.QuadPart/2000000.0,sum};return s;}
static double median(int width,uint64_t*sum){double q[7];for(int i=0;i<7;i++){Sample s=run(width);q[i]=s.ns;*sum^=s.sum;}
  for(int i=0;i<7;i++)for(int j=i+1;j<7;j++)if(q[j]<q[i]){double x=q[i];q[i]=q[j];q[j]=x;}return q[3];}
int main(void){uint64_t sum=0;run(4);run(16);run(32);double a=median(4,&sum),b=median(16,&sum),c=median(32,&sum);
  puts("benchmark_method=noinline,same-recurrence,consumed-checksum,warmup,median-seven");puts("benchmark_iterations=2000000");
  puts("checksums=consumed");printf("checksum=%016llx\n",(unsigned long long)(sum^consumed));
  printf("scalar_ns_per_guest_instruction=%.3f\n",a);printf("simd128_ns_per_guest_instruction=%.3f\n",b);
  printf("simd256_ns_per_guest_instruction=%.3f\n",c);return 0;}
"#
}
