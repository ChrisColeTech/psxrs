//! The census table's forms and the cases made from each.

use std::collections::BTreeSet;

use iced_x86::{Code, Decoder, DecoderOptions, FlowControl, Instruction, OpKind, Register};
use translator::{InstructionSupport, instruction_support};

use crate::operands::{CHOICES, encode, immediate_kind};
use crate::status::{ROUND_FORMS, round_immediates};
pub const BASE: u64 = 0x2_0000_0000;
pub const STRIDE: u64 = 64;

/// How the harness treats a case; `data/form_compare.c` has the same list.
#[derive(Clone, Copy, PartialEq)]
pub enum Rule {
    Plain,
    Shift,
    Scan,
    BitString,
    Strings,
    Popf,
    Mxcsr,
    Approximate,
    X87,
    Dot,
}

pub struct Form {
    pub name: String,
    pub total: u64,
    /// Neptunia, Burst and GTA VI, proven code and demand roots together.
    pub sites: [u64; 3],
    pub immediates: Vec<i64>,
}

pub struct Case {
    pub form: usize,
    pub name: String,
    pub address: u64,
    pub bytes: Vec<u8>,
    pub instruction: Instruction,
    pub rule: Rule,
    pub base: u32,
}

/// Forms outside the census: Tetris Forever's unsigned saturating subtracts, with a register and
/// (`m`) a memory source, and `fsincos`, which no title in the census uses. They follow the
/// census's forms and have no sites.
const EXTRA: [&str; 13] = [
    "Fsincos",
    "Psubusb_xmm_xmmm128",
    "Psubusb_xmm_xmmm128 m", // the round forms are in `status.rs`
    "Psubusw_xmm_xmmm128",
    "Psubusw_xmm_xmmm128 m",
    "VEX_Vpsubusb_xmm_xmm_xmmm128",
    "VEX_Vpsubusb_xmm_xmm_xmmm128 m",
    "VEX_Vpsubusw_xmm_xmm_xmmm128",
    "VEX_Vpsubusw_xmm_xmm_xmmm128 m",
    "VEX_Vpsubusb_ymm_ymm_ymmm256",
    "VEX_Vpsubusb_ymm_ymm_ymmm256 m",
    "VEX_Vpsubusw_ymm_ymm_ymmm256",
    "VEX_Vpsubusw_ymm_ymm_ymmm256 m",
];

#[test]
fn every_extra_form_gets_a_case() {
    for (index, form) in extra().enumerate() {
        let mut out = Vec::new();
        assert_eq!(cases(index, &form, &mut out), Ok(()), "{}", form.name);
    }
}

fn extra() -> impl Iterator<Item = Form> {
    EXTRA.iter().chain(&ROUND_FORMS).map(|name| Form {
        name: (*name).to_owned(),
        total: 0,
        sites: [0; 3],
        immediates: Vec::new(),
    })
}

pub fn forms(table: &str) -> Vec<Form> {
    let parse = |text: &str| text.parse::<u64>().unwrap();
    let rows = table.lines().skip(1).map(|line| {
        let f: Vec<_> = line.split('\t').collect();
        let values = f[8].split(',').filter_map(|value| value.parse().ok());
        Form {
            name: f[0].to_owned(),
            total: parse(f[1]),
            sites: [2, 4, 6].map(|n| parse(f[n]) + parse(f[n + 1])),
            immediates: values.collect(),
        }
    });
    rows.chain(extra()).collect()
}

const AMD_ONLY: [&str; 7] = ["SSE4A", "CLZERO", "MONITORX", "XOP", "FMA4", "TBM", "D3NOW"];
/// Their results come from the machine, or they load state this harness needs.
const SYSTEM: [&str; 24] = [
    "Cpuid",
    "Rdtsc",
    "Rdtscp",
    "Xgetbv",
    "Xsetbv",
    "Sldt",
    "Str",
    "Lar",
    "Lsl",
    "Verr",
    "Verw",
    "Smsw",
    "Sgdt",
    "Sidt",
    "Rdrand",
    "Rdseed",
    "Enter",
    "In",
    "Out",
    "Wait",
    "Xsave",
    "Xrstor",
    "Fxrstor",
    "Fxrstor64",
];

pub fn excluded(code: Code) -> Option<&'static str> {
    let mnemonic = format!("{:?}", code.mnemonic());
    let features = code.cpuid_features().iter().map(|f| format!("{f:?}"));
    if features.into_iter().any(|f| AMD_ONLY.contains(&f.as_str())) {
        Some("AMD only, this CPU cannot run it")
    } else if code.flow_control() != FlowControl::Next {
        Some("control flow or a trap")
    } else if code.is_privileged() || SYSTEM.contains(&mnemonic.as_str()) {
        Some("system instruction")
    } else {
        None
    }
}

fn rule(i: &Instruction) -> Rule {
    let name = format!("{:?}", i.mnemonic()).to_lowercase();
    let mmx = (0..i.op_count()).any(|n| {
        let register = i.op_register(n);
        (Register::MM0..=Register::MM7).contains(&register)
    });
    let implicit = |n| matches!(i.op_kind(n), OpKind::MemorySegRSI | OpKind::MemoryESRDI);
    match name.as_str() {
        "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr" | "shld" | "shrd" => {
            Rule::Shift
        }
        "bsf" | "bsr" => Rule::Scan,
        "bt" | "bts" | "btr" | "btc"
            if i.op0_kind() == OpKind::Memory && i.op1_kind() == OpKind::Register =>
        {
            Rule::BitString
        }
        "dpps" | "vdpps" => Rule::Dot,
        "popfq" | "popf" => Rule::Popf,
        "ldmxcsr" | "vldmxcsr" => Rule::Mxcsr,
        "rcpps" | "rcpss" | "rsqrtps" | "rsqrtss" | "vrcpps" | "vrcpss" | "vrsqrtps"
        | "vrsqrtss" => Rule::Approximate,
        "maskmovdqu" | "vmaskmovdqu" | "maskmovq" => Rule::Strings,
        _ if i.op_count() > 0 && (0..i.op_count()).any(implicit) => Rule::Strings,
        _ if mmx || name.starts_with('f') || name == "emms" => Rule::X87,
        _ => Rule::Plain,
    }
}

/// The immediates a form is tried with: those the titles use most, and counts and lane numbers
/// around every width. A legacy compare defines only its eight predicates.
fn immediates(code: Code, form: &Form) -> Vec<i64> {
    let Some(kind) = code
        .op_code()
        .op_kinds()
        .iter()
        .find_map(|k| immediate_kind(*k))
    else {
        return vec![0];
    };
    if !matches!(kind, OpKind::Immediate8) {
        return vec![1, -1, 0x7f, -0x80, 0x1234_5678, 0x8000_0000];
    }
    let mut values: BTreeSet<i64> = form.immediates.iter().copied().collect();
    values.extend([
        0, 1, 2, 3, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 0x1b, 0xe4, 255,
    ]);
    let name = format!("{:?}", code.mnemonic()).to_lowercase();
    if name.contains("cmp") && ["ps", "pd", "ss", "sd"].iter().any(|s| name.ends_with(s)) {
        values = (0..if name.starts_with('v') { 32 } else { 8 }).collect();
    } else if name.contains("round") {
        values = round_immediates();
    } else if name.contains("pcmpistr") || name.contains("pcmpestr") {
        values = (0..128)
            .step_by(2)
            .chain([1, 3, 5, 9, 13, 0x1d, 0x4d])
            .collect();
    }
    values.into_iter().collect()
}

/// Appends the form's cases, or says why there are none.
pub fn cases(index: usize, form: &Form, out: &mut Vec<Case>) -> Result<(), String> {
    let (name, prefixes) = form.name.split_once(' ').unwrap_or((&form.name, ""));
    let code = Code::values().find(|code| format!("{code:?}") == name);
    let code = code.ok_or("unknown to iced")?;
    if let Some(reason) = excluded(code) {
        return Err(reason.to_owned());
    }
    let mut seen = BTreeSet::new();
    let mut reason = "operands the generator does not make".to_owned();
    for (number, choice) in CHOICES.iter().enumerate() {
        let all = immediates(code, form);
        let some = if number == 0 { all.len() } else { 3 };
        for value in all.into_iter().take(some) {
            let address = BASE + out.len() as u64 * STRIDE;
            let Some(bytes) = encode(code, prefixes, choice, value, address) else {
                continue;
            };
            let options = DecoderOptions::NONE;
            let instruction = Decoder::with_ip(64, &bytes, address, options).decode();
            let rule = rule(&instruction);
            // A bit string's index is kept small, so it cannot also be the base.
            let index_is_base = rule == Rule::BitString && choice.name == "base=reg";
            if instruction.code() != code || index_is_base || !seen.insert(bytes.clone()) {
                continue;
            }
            match instruction_support(&instruction) {
                InstructionSupport::Implemented => {}
                InstructionSupport::NamedUnsupported(why) | InstructionSupport::Invalid(why) => {
                    reason = format!("not lowered, a named stop: {why}");
                    continue;
                }
            }
            out.push(Case {
                form: index,
                name: format!("{} [{}] imm={value}", form.name, choice.name),
                address,
                bytes,
                rule,
                instruction,
                base: choice.base,
            });
        }
    }
    if out.last().is_some_and(|case| case.form == index) {
        Ok(())
    } else {
        Err(reason)
    }
}
