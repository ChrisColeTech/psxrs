#![allow(clippy::unwrap_used)]

//! Opt-in (`PSXRS_FORM_CENSUS=<title>=<path>`): counts the instruction forms of one title, over the
//! same extents a build translates, into `target/form-census/<title>.tsv`. Nothing is compiled.
//! `PSXRS_FORM_CENSUS=merge` joins the titles' files into the table `forms.tsv`, most used first,
//! and with `PSXRS_EVIDENCE=1` writes it to the evidence folder too.
//!
//! A form is iced's `Code` (mnemonic, operand widths, legacy or VEX), then `m` when an operand is
//! in memory, then any `lock`/`rep`/`repne` prefix. `code` counts proven functions, `demand` the
//! demand roots, which can hold data; the immediates seen are listed most used first.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use iced_x86::{Decoder, DecoderOptions, Instruction, OpKind};
use loader::model::LiftFunction;

const IMMEDIATES: usize = 16;

#[derive(Default)]
struct Row {
    code: u64,
    demand: u64,
    immediates: BTreeMap<u8, u64>,
}

type Rows = BTreeMap<String, Row>;

fn form(i: &Instruction) -> String {
    let memory = (0..i.op_count()).any(|operand| i.op_kind(operand) == OpKind::Memory);
    let mut name = format!("{:?}", i.code());
    let parts = [
        (memory, " m"),
        (i.has_lock_prefix(), " lock"),
        (i.has_rep_prefix() && i.is_string_instruction(), " rep"),
        (i.has_repne_prefix() && i.is_string_instruction(), " repne"),
    ];
    for (_, part) in parts.into_iter().filter(|(present, _)| *present) {
        name += part;
    }
    name
}

fn count(rows: &mut Rows, functions: &[LiftFunction], demand: bool) {
    for raw in functions.iter().flat_map(|function| &function.instructions) {
        let i = Decoder::with_ip(64, &raw.bytes, raw.address, DecoderOptions::NONE).decode();
        let row = rows.entry(form(&i)).or_default();
        if demand {
            row.demand += 1;
        } else {
            row.code += 1;
        }
        let last = i.op_count().wrapping_sub(1);
        if i.op_count() > 0 && i.op_kind(last) == OpKind::Immediate8 {
            *row.immediates.entry(i.immediate8()).or_default() += 1;
        }
    }
}

fn table(rows: &Rows) -> String {
    let mut text = String::new();
    for (name, row) in rows {
        let mut seen: Vec<_> = row.immediates.iter().collect();
        seen.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
        let seen: Vec<_> = seen.iter().map(|(v, n)| format!("{v}:{n}")).collect();
        let seen = seen.join(",");
        writeln!(text, "{name}\t{}\t{}\t{seen}", row.code, row.demand).unwrap();
    }
    text
}

fn parse(path: &Path) -> Rows {
    let mut rows = Rows::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let pairs = fields[3].split(',').filter(|pair| !pair.is_empty());
        let immediates = pairs
            .map(|pair| pair.split_once(':').unwrap())
            .map(|(value, count)| (value.parse().unwrap(), count.parse().unwrap()))
            .collect();
        let row = Row {
            code: fields[1].parse().unwrap(),
            demand: fields[2].parse().unwrap(),
            immediates,
        };
        rows.insert(fields[0].to_owned(), row);
    }
    rows
}

fn merge(folder: &Path) -> String {
    let titles = ["neptunia", "burst", "gta6"];
    let parts = titles.map(|title| parse(&folder.join(format!("{title}.tsv"))));
    let mut names = BTreeMap::<&String, u64>::new();
    for (name, row) in parts.iter().flatten() {
        *names.entry(name).or_default() += row.code + row.demand;
    }
    let mut order: Vec<_> = names.into_iter().collect();
    order.sort_by_key(|(name, total)| (std::cmp::Reverse(*total), *name));
    let mut text = String::from("form\ttotal");
    for title in titles {
        write!(text, "\t{title}-code\t{title}-demand").unwrap();
    }
    text += "\timmediates\n";
    for (name, total) in order {
        write!(text, "{name}\t{total}").unwrap();
        let mut immediates = BTreeMap::<u8, u64>::new();
        for part in &parts {
            let empty = Row::default();
            let row = part.get(name).unwrap_or(&empty);
            write!(text, "\t{}\t{}", row.code, row.demand).unwrap();
            for (value, count) in &row.immediates {
                *immediates.entry(*value).or_default() += count;
            }
        }
        let mut seen: Vec<_> = immediates.into_iter().collect();
        seen.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let seen: Vec<_> = seen
            .iter()
            .take(IMMEDIATES)
            .map(|s| s.0.to_string())
            .collect();
        writeln!(text, "\t{}", seen.join(",")).unwrap();
    }
    text
}

#[test]
fn a_title_form_census() {
    let Ok(request) = std::env::var("PSXRS_FORM_CENSUS") else {
        return;
    };
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/form-census");
    std::fs::create_dir_all(&folder).unwrap();
    if request == "merge" {
        let table = merge(&folder);
        std::fs::write(folder.join("forms.tsv"), &table).unwrap();
        if std::env::var_os("PSXRS_EVIDENCE").is_some() {
            let evidence = folder.join("../../docs/waves/evidence/lift3-forms-20261201.tsv");
            std::fs::write(evidence, table).unwrap();
        }
        return;
    }
    let (title, path) = request.split_once('=').unwrap();
    let program = loader::load_lift_program(Path::new(path)).unwrap();
    let mut rows = Rows::new();
    for module in &program.modules {
        count(&mut rows, &module.functions, false);
        count(&mut rows, &module.dynamic_functions, true);
        println!("{} {}", module.path, module.sha256);
    }
    let code: u64 = rows.values().map(|row| row.code).sum();
    let demand: u64 = rows.values().map(|row| row.demand).sum();
    println!("{title}: forms={} code={code} demand={demand}", rows.len());
    assert_eq!(code, program.ownership.strong_instructions);
    std::fs::write(folder.join(format!("{title}.tsv")), table(&rows)).unwrap();
}

#[test]
fn forms_name_the_encoding_the_memory_operand_and_the_prefixes() {
    let cases: [(&[u8], &str); 4] = [
        (&[0x0f, 0x58, 0xc1], "Addps_xmm_xmmm128"),
        (&[0xc5, 0xfc, 0x58, 0x06], "VEX_Vaddps_ymm_ymm_ymmm256 m"),
        (&[0xf0, 0x01, 0x06], "Add_rm32_r32 m lock"),
        (&[0xf3, 0xa4], "Movsb_m8_m8 rep"),
    ];
    for (bytes, expected) in cases {
        let i = Decoder::with_ip(64, bytes, 0, DecoderOptions::NONE).decode();
        assert_eq!(form(&i), expected);
    }
}
