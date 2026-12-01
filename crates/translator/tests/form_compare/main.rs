#![allow(clippy::unwrap_used)]

//! The titles' instruction forms against the host CPU (W-LIFT3), in order of use. The forms are
//! read from the census table (`form_census.rs`), the cases are made from iced's operand
//! descriptions (`cases.rs`, `operands.rs`), and `data/form_compare.c` runs each case's bytes on
//! the host and as lifted C from one state. The default run only builds some cases; with
//! `PSXRS_LIFT_PROBE` they are compiled with the production flags, run (`harness.rs`) and
//! reported in `target/form-compare/results.tsv`. `PSXRS_FORM_FILTER=<text>` keeps the matching
//! forms and `PSXRS_FORM_ROUNDS=<n>` sets the inputs a case gets.

mod cases;
mod harness;
mod operands;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use cases::{Case, Form};

const TABLE: &str = include_str!("../../../../docs/waves/evidence/lift3-forms-20261201.tsv");

fn generate(forms: &[Form]) -> (Vec<Case>, BTreeMap<usize, String>) {
    let (mut all, mut reasons) = (Vec::new(), BTreeMap::new());
    for (index, form) in forms.iter().enumerate() {
        if let Err(reason) = cases::cases(index, form, &mut all) {
            reasons.insert(index, reason);
        }
    }
    (all, reasons)
}

#[test]
fn every_common_form_gets_a_case() {
    let mut forms = cases::forms(TABLE);
    forms.truncate(150);
    let (all, reasons) = generate(&forms);
    assert!(all.len() > 500, "{}", all.len());
    for (form, reason) in reasons {
        assert_eq!(reason, "control flow or a trap", "{}", forms[form].name);
    }
}

#[test]
fn the_forms_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let mut forms = cases::forms(TABLE);
    if let Ok(filter) = std::env::var("PSXRS_FORM_FILTER") {
        forms.retain(|form| form.name.contains(&filter));
    }
    let (all, reasons) = generate(&forms);
    let folder: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/form-compare");
    let report = harness::run(&folder, &all);
    // Per form: cases, wrong cases, cases where only MXCSR's status differs, the first difference.
    let mut results = BTreeMap::<usize, (u32, u32, u32, String)>::new();
    for line in report.lines() {
        let f: Vec<_> = line.split('\t').collect();
        let entry = results.entry(f[1].parse().unwrap()).or_default();
        entry.0 += 1;
        entry.2 += u32::from(f[4] != "0");
        if f[3] != "0" {
            if entry.1 == 0 {
                entry.3 = format!("{}: {} inputs, {}", f[2], f[3], f[7]);
            }
            entry.1 += 1;
        }
    }
    let mut text = String::from("form\ttotal\tneptunia\tburst\tgta6\tcases\twrong\tmxcsr\tnote\n");
    let (mut sites, mut compared, mut wrong) = ([0; 3], [0; 3], 0);
    for (index, form) in forms.iter().enumerate() {
        let (cases, bad, status, note) = results.remove(&index).unwrap_or_default();
        let note = reasons.get(&index).unwrap_or(&note);
        let [a, b, c] = form.sites;
        let (name, total) = (&form.name, form.total);
        let row = format!("{name}\t{total}\t{a}\t{b}\t{c}\t{cases}\t{bad}\t{status}\t{note}");
        writeln!(text, "{row}").unwrap();
        wrong += u32::from(bad > 0);
        for title in 0..3 {
            sites[title] += form.sites[title];
            compared[title] += if cases > 0 { form.sites[title] } else { 0 };
        }
    }
    std::fs::write(folder.join("results.tsv"), text).unwrap();
    let forms = forms.len();
    let summary = format!(
        "forms={forms} compared={} cases={} wrong={wrong} sites={sites:?} compared-sites={compared:?}",
        forms - reasons.len(),
        all.len()
    );
    println!("{summary}");
    assert_eq!(wrong, 0, "{summary}");
}
