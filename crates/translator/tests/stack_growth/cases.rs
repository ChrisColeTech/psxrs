//! Loops whose every round leaves one lifted function for another, once for each way to leave and
//! each kind of body. `A` is the body; it counts `ecx` down and returns at zero. `B` goes back to
//! `A`. The harness sets `rax` to `B`, `rbx` and `[rdi+8]` to `A`, and `rdx` to a lone `ret`.

use std::collections::BTreeSet;

use translator::{
    Chunk, DecodedFunction, EmitOptions, JumpTable, decode_function, emit_chunks, leaving_targets,
};

const START: u64 = 0x2_1000_0000;
const STEP: u64 = 0x200;
/// Where `A` is in its case: `B` can be just before it.
const BODY: u64 = 0x80;
/// The lone `ret`, in the last case's place plus one.
const LEAF: &[u8] = &[0xc3];

/// The body whose compiled code saves a vector register.
pub const SAVES: &str = "saved vector register";
#[rustfmt::skip]
const BODIES: &[(&str, &[u8])] = &[
    // add rsi,rcx
    ("integer", &[0x48, 0x01, 0xce]),
    // addps xmm0,xmm1
    ("float", &[0x0f, 0x58, 0xc1]),
    // vaddps ymm0,ymm1,ymm0
    ("float256", &[0xc5, 0xf4, 0x58, 0xc0]),
    // vfmadd213ps ymm0,ymm1,ymm2
    ("fma256", &[0xc4, 0xe2, 0x75, 0xa8, 0xc2]),
    // mov r9d,2; again: vmovups ymm0,[rdi+96]; vmulps ymm1,ymm0,[rdi+32]
    // vfmadd213ps ymm0,ymm1,[rdi+64]; vfmadd231ss xmm2,xmm1,[rdi+96]; vmovups [rdi+32],ymm0
    // vbroadcastss ymm3,[rdi+4]; vaddps ymm3,ymm3,ymm1; vmovaps [rdi+64],ymm3
    // dec r9d; jne again
    (SAVES, &[0x41, 0xb9, 2, 0, 0, 0, 0xc5, 0xfc, 0x10, 0x47, 0x60, 0xc5, 0xfc, 0x59, 0x4f, 0x20, 0xc4, 0xe2, 0x75, 0xa8,
        0x47, 0x40, 0xc4, 0xe2, 0x71, 0xb9, 0x57, 0x60, 0xc5, 0xfc, 0x11, 0x47, 0x20, 0xc4, 0xe2,
        0x7d, 0x18, 0x5f, 4, 0xc5, 0xe4, 0x58, 0xd9, 0xc5, 0xfc, 0x29, 0x5f, 0x40, 0x41, 0xff,
        0xc9, 0x75, 0xd1]),
    // stmxcsr [rdi]; addps xmm0,xmm1; ldmxcsr [rdi]
    (
        "mxcsr",
        &[0x0f, 0xae, 0x1f, 0x0f, 0x58, 0xc1, 0x0f, 0xae, 0x17],
    ),
    // fld1; fstp st0
    ("x87", &[0xd9, 0xe8, 0xdd, 0xd8]),
    // addps xmm0,xmm1; then roundps xmm2,xmm0,1, or fld1; fadd st0,st0; fstp st0. These come
    // last, so nothing raises again the MXCSR flags that they must keep.
    (
        "round",
        &[0x0f, 0x58, 0xc1, 0x66, 0x0f, 0x3a, 8, 0xd0, 1],
    ),
    (
        "float and x87",
        &[0x0f, 0x58, 0xc1, 0xd9, 0xe8, 0xd8, 0xc0, 0xdd, 0xd8],
    ),
];

const KINDS: [&str; 9] = [
    "direct",
    "indirect",
    "table",
    "table's default",
    "loop",
    "runs on",
    "resumable",
    CALLS,
    CALLED,
];
const CALLS: &str = "after a call";
/// Each round also goes through a lone `jmp`, and the loop starts in a caller that the compiler
/// copies that jump into. The jump in the copy has to come back to the caller, so it is a call:
/// one for the guest's call, not one for every round.
pub const CALLED: &str = "called directly";

pub struct Case {
    pub name: String,
    pub body: &'static str,
    /// Where the guest starts: `A`, or the caller of `A`.
    pub entry: u64,
    pub a: u64,
    pub b: u64,
    pub functions: Vec<(u64, Vec<u8>)>,
    pub kind: &'static str,
}

impl Case {
    /// Whether each round also makes a guest call through the dispatcher.
    pub fn calls(&self) -> bool {
        self.kind == CALLS
    }
}

/// A branch with a 32-bit displacement, at `at`.
fn branch(opcode: &[u8], at: u64, target: u64) -> Vec<u8> {
    let next = at + opcode.len() as u64 + 4;
    [opcode, &(target.wrapping_sub(next) as u32).to_le_bytes()].concat()
}

fn case(index: usize, kind: &'static str, body: &'static str, work: &[u8]) -> Case {
    let a = START + index as u64 * STEP + BODY;
    let mut code = work.to_vec();
    let back = |b: u64| branch(&[0xe9], b, a);
    let (b, second);
    match kind {
        // dec ecx; je out; jmp rax; out: ret. B: jmp [rdi+8], jmp A, or jmp rbx
        "indirect" | "table" | "table's default" => {
            code.extend([0xff, 0xc9, 0x74, 2, 0xff, 0xe0, 0xc3]);
            b = a + code.len() as u64;
            second = match kind {
                "indirect" => vec![0xff, 0x67, 8],
                "table" => back(b),
                _ => vec![0xff, 0xe3],
            };
        }
        // loop B; ret. B: jmp A
        "loop" => {
            code.extend([0xe2, 1, 0xc3]);
            b = a + code.len() as u64;
            second = back(b);
        }
        // dec ecx; jne B; ret. B is the nop before A.
        "runs on" => {
            b = a - 1;
            code.extend([0xff, 0xc9]);
            code.extend(branch(&[0x0f, 0x85], a + code.len() as u64, b));
            code.push(0xc3);
            second = vec![0x90];
        }
        // dec ecx; jne B; ret, after `call rdx` in one kind. B: jmp A
        _ => {
            if kind == CALLS {
                code.extend([0xff, 0xd2]);
            }
            code.extend([0xff, 0xc9]);
            b = a + code.len() as u64 + 7;
            code.extend(branch(&[0x0f, 0x85], a + code.len() as u64, b));
            code.push(0xc3);
            second = back(b);
        }
    }
    let mut functions = vec![(a, code), (b, second)];
    let mut entry = a;
    if kind == CALLED {
        // call T; add r11d,1; ret. The addition sets every flag, as a caller does not see its
        // callee's. T: jmp A. B: jmp T
        entry = a - BODY;
        let thunk = entry + 0x20;
        let call = branch(&[0xe8], entry, thunk);
        functions[1].1 = branch(&[0xe9], b, thunk);
        functions.push((entry, [&call[..], &[0x41, 0x83, 0xc3, 1, 0xc3]].concat()));
        functions.push((thunk, branch(&[0xe9], thunk, a)));
    }
    Case {
        name: format!("{kind}, {body}"),
        functions,
        entry,
        a,
        b,
        kind,
        body,
    }
}

pub fn cases() -> Vec<Case> {
    let pairs = KINDS
        .iter()
        .flat_map(|kind| BODIES.iter().map(move |body| (*kind, *body)));
    let numbered = pairs.enumerate();
    numbered
        .map(|(index, (kind, (body, work)))| case(index, kind, body, work))
        .collect()
}

pub fn leaf(cases: &[Case]) -> u64 {
    START + cases.len() as u64 * STEP
}

/// The loader's table for the one indirect jump of a `table` case's function.
fn table(case: &Case, function: &DecodedFunction) -> Vec<JumpTable> {
    let targets = match case.kind {
        "table" => vec![case.b],
        // Nothing the jump goes to, so it takes the switch's default.
        "table's default" => vec![case.a + 0x1000_0000],
        _ => return Vec::new(),
    };
    let jumps = function.instructions.iter();
    jumps
        .filter(|instruction| instruction.is_jmp_near_indirect())
        .map(|jump| JumpTable {
            branch: jump.ip(),
            table: 0,
            targets: targets.clone(),
        })
        .collect()
}

/// `A` and `B` are in different chunks, so that neither can be compiled into the other. A caller
/// and the jump it calls are both in `A`'s chunk.
pub fn emitted(cases: &[Case]) -> Vec<Chunk> {
    let decode = |start: u64, bytes: &[u8]| {
        decode_function("case", bytes, start, start + bytes.len() as u64).unwrap()
    };
    let callers = cases.iter().flat_map(|case| &case.functions[2..]);
    let mut functions: Vec<_> = callers
        .map(|(start, bytes)| decode(*start, bytes))
        .collect();
    let first = functions.len() + cases.len();
    for index in 0..2 {
        for case in cases {
            let (start, bytes) = &case.functions[index];
            let function = decode(*start, bytes);
            let tables = table(case, &function);
            let function = function.with_tables(tables);
            let indirect = function.instructions.iter();
            let indirect = indirect.filter(|i| i.is_jmp_near_indirect()).count();
            assert!(
                indirect + leaving_targets(&function).len() > 0,
                "{}",
                case.name
            );
            functions.push(function);
        }
    }
    functions.push(decode(leaf(cases), LEAF));
    let resumable: BTreeSet<u64> = cases
        .iter()
        .filter(|case| case.kind == "resumable")
        .flat_map(|case| [case.a, case.b])
        .collect();
    let options = EmitOptions {
        functions_per_chunk: first,
        resume_points: resumable,
        // The host's flags at the end are compared too: the exact mode.
        exact_flags: true,
        ..EmitOptions::default()
    };
    emit_chunks(&functions, &options).unwrap()
}
