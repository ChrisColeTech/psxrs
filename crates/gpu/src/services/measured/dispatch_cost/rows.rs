//! A packet is billed to its last attempted path, including earlier refusals. Program
//! overflow keeps the path and all costs, not an arbitrary sample extrapolated to the rest.
use std::sync::atomic::Ordering;

use super::before::Before;
use super::recorder_cost::{self, Costs};
use super::resolve::Resolve;
use super::scopes::{PARTS, Part};
use super::{Group, OPCODES, OUTSIDE, Span, Totals};
use crate::constants::dispatch_cost::PROGRAM_PATHS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Path {
    #[default]
    Unknown,
    Lane,
    Wave,
    Checked,
    NoStores,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Program {
    #[default]
    Missing,
    Hash(u64),
    Overflow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    pub path: Path,
    pub program: Program,
}

#[derive(Debug, Default)]
pub(super) struct Row {
    pub recorder: Option<Box<Costs>>,
    pub before: Before,
    pub resolve: Resolve,
    pub ok: u64,
    pub error: u64,
    pub zero: u64,
    pub short: u64,
    pub again: u64,
    pub records: u64,
    pub direct: u64,
    pub copied: u64,
    pub settles: u64,
    pub settle_ns: u128,
    pub own: u128,
    pub parts: [u128; PARTS.len()],
    pub invalid: u64,
}

impl Row {
    pub(super) fn finish(&mut self, body: &[u32], ok: bool) {
        self.before.finish(self.parts[Part::Before as usize]);
        self.resolve.finish(self.parts[Part::Resolve as usize]);
        self.finish_recorder();
        self.ok = u64::from(ok);
        self.error = u64::from(!ok);
        match body.get(..3) {
            Some(dims) => self.zero = u64::from(dims.contains(&0)),
            None => self.short = 1,
        }
        if self.classified() > self.own {
            self.invalid += 1;
        }
    }

    fn merge(&mut self, other: &Self) {
        self.merge_recorder(other);
        self.before.merge(&other.before);
        self.resolve.merge(&other.resolve);
        self.ok += other.ok;
        self.error += other.error;
        self.zero += other.zero;
        self.short += other.short;
        self.again += other.again;
        self.records += other.records;
        self.direct += other.direct;
        self.copied += other.copied;
        self.settles += other.settles;
        self.settle_ns += other.settle_ns;
        self.own += other.own;
        self.invalid += other.invalid;
        for (mine, theirs) in self.parts.iter_mut().zip(other.parts) {
            *mine += theirs;
        }
    }

    fn classified(&self) -> u128 {
        self.parts.iter().sum()
    }

    fn detail(&self, name: &str, before: &mut Vec<String>, resolve: &mut Vec<String>) {
        before.push(self.before.line(name, self.parts[Part::Before as usize]));
        resolve.push(self.resolve.line(name, self.parts[Part::Resolve as usize]));
    }

    fn line(&self, name: &str) -> String {
        let parts = PARTS
            .iter()
            .zip(self.parts)
            .map(|(name, ns)| format!("{name}_ns={ns}"))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "dispatch-cost {name} ok={} error={} zero_dims={} short={} again={} lane_records={} \
             direct_bindings={} copied_or_kept={} own_ns={} {parts} residual_ns={} invalid={} \
             nested_settles={} nested_settle_ns={}",
            self.ok,
            self.error,
            self.zero,
            self.short,
            self.again,
            self.records,
            self.direct,
            self.copied,
            self.own,
            self.own.saturating_sub(self.classified()),
            self.invalid,
            self.settles,
            self.settle_ns
        )
    }
}

impl Group {
    pub(super) fn add(&mut self, mut key: Key, row: &Row) {
        if matches!(key.program, Program::Hash(_)) && !self.rows.contains_key(&key) {
            if self.named == PROGRAM_PATHS {
                key.program = Program::Overflow;
            } else {
                self.named += 1;
            }
        }
        self.rows.entry(key).or_default().merge(row);
    }
}

pub(super) fn append(totals: &Totals, lines: &mut Vec<String>) {
    let empty = Group::default();
    let group = totals.dispatch.as_deref().unwrap_or(&empty);
    let mut sum = Row::default();
    let mut overflow = 0;
    for (key, row) in &group.rows {
        sum.merge(row);
        if key.program == Program::Overflow {
            overflow += row.ok + row.error;
        }
    }
    let (direct, own) = totals.spans[Span::Dispatches as usize];
    let (settles, settle) = totals.spans[Span::WaveSettles as usize];
    lines.push(format!(
        "dispatch-cost v=1 sample=all submits={} legacy_draws={} legacy_dispatches={direct} \
         legacy_own_ns={} settles={settles} settle_ns={} key_limit={PROGRAM_PATHS} \
         overflow_packets={overflow} missing_submit_data={}",
        totals.submits,
        totals.spans[Span::Draws as usize].0,
        own.as_nanos(),
        settle.as_nanos(),
        totals.submits != 0 && totals.dispatch.is_none()
    ));
    for (i, (_, name)) in OPCODES.iter().enumerate() {
        let returned = &group.packets[i];
        lines.push(format!(
            "dispatch-cost opcode={name} ok_including_skip={} zero_skip={} error={} \
             outside_open_unclassified_swap={}",
            returned.ok,
            returned.zero_skip,
            returned.error,
            OUTSIDE[i].swap(0, Ordering::Relaxed)
        ));
    }
    lines.push(sum.line("total"));
    let (mut before, mut resolve) = (Vec::new(), Vec::new());
    sum.detail("total", &mut before, &mut resolve);
    let mut recorder = Vec::new();
    recorder_cost::append(&sum, "total", &mut recorder);
    for (key, row) in &group.rows {
        let program = match key.program {
            Program::Hash(hash) => format!("{hash:016x}"),
            Program::Missing => "missing".to_owned(),
            Program::Overflow => "overflow".to_owned(),
        };
        let name = format!("path={:?} program={program}", key.path);
        lines.push(row.line(&name));
        row.detail(&name, &mut before, &mut resolve);
        recorder_cost::append(row, &name, &mut recorder);
    }
    lines.extend(before);
    lines.extend(resolve);
    group.shells.append(lines);
    lines.extend(recorder);
}
