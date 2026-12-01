#![allow(clippy::unwrap_used)]

//! The titles' instruction forms against the host CPU (W-LIFT3), in order of use. The forms are
//! read from the census table (`form_census.rs`), the cases are made from iced's operand
//! descriptions (`cases.rs`, `operands.rs`), and `data/form_compare.c` runs each case's bytes on
//! the host and as lifted C from one state. The default run only builds some cases; with
//! `PSXRS_LIFT_PROBE` they are compiled with the production flags, run (`harness.rs`) and
//! reported in `target/form-compare/results.tsv`. `PSXRS_FORM_FILTER=<text>` keeps the matching
//! forms, `PSXRS_FORM_ROUNDS=<n>` sets the inputs a case gets, and `PSXRS_EVIDENCE=<label>` also
//! writes the forms that differ or are not compared to the evidence folder.

mod cases;
mod flow;
mod harness;
mod operands;
mod status;

use std::collections::{BTreeMap, BTreeSet};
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
    let report = harness::run(&folder, &all, cases::STRIDE);
    // Per form: cases, wrong cases, cases where only MXCSR's status differs, the first difference.
    let mut results = BTreeMap::<usize, (u32, u32, u32, String)>::new();
    for line in report.lines() {
        let f: Vec<_> = line.split('\t').collect();
        let form: usize = f[1].parse().unwrap();
        let entry = results.entry(form).or_default();
        entry.0 += 1;
        entry.2 += u32::from(f[4] != "0");
        // MXCSR's flags must be the host's too, unless the lowering does not claim them.
        if f[3] != "0" {
            if entry.1 == 0 {
                entry.3 = format!("{}: {} inputs, {}", f[2], f[3], f[7]);
            }
            entry.1 += 1;
        } else if f[4] != "0" && !status::unclaimed(&forms[form].name, f[2]) {
            if entry.1 == 0 {
                entry.3 = format!("{}: {} inputs, MXCSR flags: {}", f[2], f[4], f[7]);
            }
            entry.1 += 1;
        }
    }
    let mut text = String::from("form\ttotal\tneptunia\tburst\tgta6\tcases\twrong\tmxcsr\tnote\n");
    let differing: BTreeSet<&str> = results
        .iter()
        .filter(|(_, result)| result.2 > 0)
        .map(|(form, _)| forms[*form].name.as_str())
        .collect();
    let exact = differing == status::unclaimed_forms();
    let all_forms = std::env::var_os("PSXRS_FORM_FILTER").is_none();
    // For the evidence: the forms that differ and the forms not compared.
    let mut kept = text.clone();
    let (mut sites, mut compared, mut wrong) = ([0; 3], [0; 3], 0);
    for (index, form) in forms.iter().enumerate() {
        let (cases, bad, status, note) = results.remove(&index).unwrap_or_default();
        let note = reasons.get(&index).unwrap_or(&note);
        let [a, b, c] = form.sites;
        let (name, total) = (&form.name, form.total);
        let row = format!("{name}\t{total}\t{a}\t{b}\t{c}\t{cases}\t{bad}\t{status}\t{note}");
        writeln!(text, "{row}").unwrap();
        if bad > 0 || cases == 0 {
            writeln!(kept, "{row}").unwrap();
        }
        wrong += u32::from(bad > 0);
        for title in 0..3 {
            sites[title] += form.sites[title];
            compared[title] += if cases > 0 { form.sites[title] } else { 0 };
        }
    }
    std::fs::write(folder.join("results.tsv"), &text).unwrap();
    if let Ok(label) = std::env::var("PSXRS_EVIDENCE") {
        let evidence = folder.join("../../docs/waves/evidence");
        let name = format!("lift3-compare-{label}-20261201.tsv");
        std::fs::write(evidence.join(name), kept).unwrap();
    }
    println!("forms whose MXCSR flags differ: {}", differing.len());
    let listed = exact || !all_forms;
    let forms_differing = format!("{differing:?}");
    let forms = forms.len();
    let summary = format!(
        "forms={forms} compared={} cases={} wrong={wrong} sites={sites:?} compared-sites={compared:?}",
        forms - reasons.len(),
        all.len()
    );
    println!("{summary}");
    assert_eq!(wrong, 0, "{summary}");
    assert!(listed, "not the forms `status.rs` names: {forms_differing}");
}
