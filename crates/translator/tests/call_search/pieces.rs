//! Lifted functions that run into the next one. The loader splits a function where another jumps
//! into it. Before this wave's fix the front piece returned to its caller, and the next piece did
//! not run; now it is dispatched (`call_compare.rs`). These are the places that fix changes.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use iced_x86::Mnemonic;
use loader::model::LiftModule;

use crate::program::{Code, Next};
use crate::report::around;

const SHOWN: usize = 40;

/// The front piece, its last instruction and the next piece, with how the piece ends.
pub fn run_into_the_next(module: &LiftModule, code: &Code) -> BTreeMap<(&'static str, u64), u64> {
    let proven = module
        .functions
        .iter()
        .map(|f| ("proven", "proven, after a call", f));
    let demand = module.dynamic_functions.iter().filter(|f| f.in_code);
    let demand = demand.map(|f| ("demand", "demand, after a call", f));
    let mut found = BTreeMap::new();
    for (kind, after_call, function) in proven.chain(demand) {
        let Some(last) = function.instructions.last() else {
            continue;
        };
        let Some(at) = code.index(last.address) else {
            continue;
        };
        // The padding after a call that never returns does not run.
        let before = code.instructions[..=at].iter().rev();
        let mut before = before.skip_while(|i| i.mnemonic() == Mnemonic::Nop);
        let dead = before.next().is_some_and(|i| {
            matches!(code.next(i), Next::Call(target) if !code.returns_from(i, target))
                && !code.labels.contains(&last.address)
        });
        if dead {
            continue;
        }
        let i = &code.instructions[at];
        let kind = match code.next(i) {
            Next::Fall | Next::Either(_) => kind,
            Next::Call(target) if code.returns_from(i, target) => after_call,
            _ => continue,
        };
        if code.index(i.next_ip()).is_some() {
            found.insert((kind, function.start), i.ip());
        }
    }
    found
}

/// The text for a person, and the counts.
pub fn report(module: &LiftModule, code: &Code) -> (String, String) {
    let found = run_into_the_next(module, code);
    let mut totals = BTreeMap::<&str, usize>::new();
    let mut text = String::new();
    for ((kind, start), ip) in &found {
        let total = totals.entry(kind).or_default();
        *total += 1;
        writeln!(text, "RunsIntoNext {kind} start={start:x} last={ip:x}").unwrap();
        if *total <= SHOWN {
            text += &around(code, *ip, 5, 5);
        }
    }
    (
        text,
        format!("  pieces that run into the next: {totals:?}\n"),
    )
}
