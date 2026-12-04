//! Guest threads start with MXCSR 0x9fc0 (flush to zero, denormals are zero), and host code never
//! runs with it. `PSXRS_LIFT_PROBE` compiles the real runner with translated SSE code, which calls
//! an import between two floating-point instructions. Two kinds of thread leave it early, with the
//! guest's MXCSR loaded: at a `ud2` two calls deep, and at a resume point that does not exist.
//! In every import and after every call into the guest, the host's MXCSR and a denormal product
//! are checked. Each thread's caller has its own MXCSR (0x3f80), which must come back.

use std::collections::BTreeSet;

use translator::{DecodedFunction, EmitOptions, decode_function, emit_chunks};

use super::precision::returned;
use super::{Runner, request};

const WORK: u64 = 0x40_0000;
const OUTER: u64 = 0x50_0000;
const TRAP: u64 = 0x50_1000;
/// Enters `OUTER` with a resume point that is not one of its own.
const LOST: u64 = 0x51_0000;
const INITIALIZER: u64 = 0x60_0000;
/// Not lifted: the dispatcher below makes it the import.
const IMPORT: u64 = 0x70_0000;

fn call(at: u64, target: u64) -> Vec<u8> {
    let next = at + 5;
    [
        &[0xe8][..],
        &(target.wrapping_sub(next) as u32).to_le_bytes(),
    ]
    .concat()
}

fn functions() -> Vec<DecodedFunction> {
    // sub rsp,0x100; mulss xmm0,xmm1 (the result is denormal); addss xmm2,xmm3 (xmm2 is)
    let mut work = vec![
        0x48, 0x81, 0xec, 0, 1, 0, 0, 0xf3, 0x0f, 0x59, 0xc1, 0xf3, 0x0f, 0x58, 0xd3,
    ];
    // movd eax,xmm0; movd ebx,xmm2; shl rbx,32; or rbx,rax; call the import; mulss xmm4,xmm1
    work.extend([0x66, 0x0f, 0x7e, 0xc0, 0x66, 0x0f, 0x7e, 0xd3]);
    work.extend([0x48, 0xc1, 0xe3, 32, 0x48, 0x09, 0xc3]);
    work.extend(call(WORK + work.len() as u64, IMPORT));
    work.extend([0xf3, 0x0f, 0x59, 0xe1]);
    // mov rax,rbx; add rsp,0x100; ret
    work.extend([0x48, 0x89, 0xd8, 0x48, 0x81, 0xc4, 0, 1, 0, 0, 0xc3]);
    // mulss xmm0,xmm1; call TRAP; mulss xmm0,xmm1 (the resume point); ret
    let mut outer = vec![0xf3, 0x0f, 0x59, 0xc1];
    outer.extend(call(OUTER + 4, TRAP));
    outer.extend([0xf3, 0x0f, 0x59, 0xc1, 0xc3]);
    // mulss xmm0,xmm1; ud2
    let trap = vec![0xf3, 0x0f, 0x59, 0xc1, 0x0f, 0x0b];
    [(WORK, work), (OUTER, outer), (TRAP, trap)]
        .into_iter()
        .map(|(start, bytes)| {
            decode_function("flush", &bytes, start, start + bytes.len() as u64).expect("decoded")
        })
        .collect()
}

/// 2^-100 * 2^-30 is denormal, and so is xmm2. The initializer, main and most threads run `WORK`.
fn guest() -> String {
    let options = EmitOptions {
        resume_points: BTreeSet::from([OUTER + 9]),
        ..EmitOptions::default()
    };
    let chunks = emit_chunks(&functions(), &options).expect("chunks");
    assert_eq!(chunks.len(), 1);
    assert!(
        chunks[0]
            .c
            .contains("default:lx_unsupported(c,p,7);return;")
    );
    format!(
        "{}\nvoid lx_dispatch(Cpu*c){{\n\
         if(c->rip=={IMPORT:#x}ull){{lx_host_import(c,0);return;}}\n\
         float big=0x1p-100f,small=0x1p-30f;uint32_t denormal=0x80000;\n\
         memcpy(c->ymm[0].bytes,&big,4);memcpy(c->ymm[1].bytes,&small,4);\n\
         memcpy(c->ymm[2].bytes,&denormal,4);memset(c->ymm[3].bytes,0,4);\n\
         if(c->rip=={LOST:#x}ull)c->resume_pc=1;\n\
         if(c->rip=={OUTER:#x}ull||c->rip=={LOST:#x}ull)LX_TAIL return f_{OUTER:x}(c);\n\
         LX_TAIL return f_{WORK:x}(c);}}\n",
        chunks[0].c
    )
}

/// Reports the host's MXCSR without its flags, and whether a denormal product is kept.
const LOOK: &str = r#"static void look(const char*kind){volatile float a=0x1p-100f,b=0x1p-30f,r=a*b;
 uint32_t bits;memcpy(&bits,(const void*)&r,4);fprintf(stderr,"HOST %s %x %d\n",kind,_mm_getcsr()&0xffc0,bits!=0);}
"#;

/// Looks in every import and after every call into the guest. Threads' own calls start with 0x3f80.
fn watched(source: String) -> String {
    // Inside the wrapper that puts the host's MXCSR back for the import.
    let import = "static void host_import(Cpu*c,uint32_t x){";
    let changes = [
        ("#define LX_SENTINEL", format!("{LOOK}#define LX_SENTINEL")),
        (import, format!("{import}look(\"import\");")),
        (
            "run_at(c,t->entry);",
            "_mm_setcsr(0x3f80);run_at(c,t->entry);look(\"thread\");_mm_setcsr(0x1f80);".into(),
        ),
        (
            "run_at(&c,inits[i]);",
            "run_at(&c,inits[i]);look(\"initializer\");".into(),
        ),
        ("output(\"DONE", "look(\"main\");output(\"DONE".into()),
    ];
    changes.iter().fold(source, |text, (from, to)| {
        assert!(text.contains(from), "{from}");
        text.replacen(from, to, 1)
    })
}

#[test]
fn guest_threads_flush_denormals_and_host_code_never_does() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let source = super::super::source(&super::super::manifest(&[INITIALIZER]), WORK);
    let source = watched(source.expect("source"));
    let mut runner = Runner::start_source("runner-flush", &source, &guest(), &[]);
    let initializer = runner.line();
    assert!(initializer.contains(" CALL 0 "), "{initializer}");
    runner.say(&format!("RES {} RETURN I 0", request(&initializer)));
    // Main waits in its import while the host calls the guest on other threads.
    let main = runner.line();
    assert!(main.contains(" CALL 0 "), "{main}");
    let starts = [
        "SPAWN 400000 0 10000 0 0",
        "INVOKE 400000 0",
        "FUNCTION 400000 0 0 0 0",
    ];
    let results = starts.map(|start| (start, returned(&mut runner, start)));
    println!("{results:x?}");
    // A thread that stopped does not ask for its destructors.
    for (start, answer) in [
        ("INVOKE 500000 0", "RES 78 ERROR"),
        ("FUNCTION 510000 0 0 0 0", "RES 78 ERROR"),
    ] {
        runner.say(&format!("REQ 78 1 {start}"));
        let line = runner.line();
        assert!(line.starts_with(answer), "{start}: {line}");
    }
    runner.say(&format!("RES {} RETURN I 0", request(&main)));
    assert!(runner.line().starts_with("DONE 0 "));
    assert_eq!(runner.exit_code(), Some(0), "{}", runner.errors());
    let errors = runner.errors();
    let mut host: Vec<_> = errors.lines().filter(|l| l.starts_with("HOST ")).collect();
    host.sort_unstable();
    println!("{host:?}");
    let expected = [
        ("HOST import 1f80 1", 2),
        ("HOST import 3f80 1", 3),
        ("HOST initializer 1f80 1", 1),
        ("HOST main 1f80 1", 1),
        ("HOST thread 3f80 1", 5),
    ];
    let expected: Vec<_> = expected
        .iter()
        .flat_map(|(line, count)| vec![*line; *count])
        .collect();
    assert_eq!(host, expected, "{errors}");
    assert!(results.iter().all(|result| result.1 == 0), "{results:x?}");
}
