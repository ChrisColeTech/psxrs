//! Offline resumable-function counts from unwind metadata and setjmp call roots.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, FlowControl};

use crate::formats::address;
use crate::model::ElfImage;

pub struct ExceptionCounts {
    pub fdes: u64,
    pub lsdas: u64,
    pub setjmp_roots: u64,
    pub resumable_functions: u64,
}

pub fn count(
    image: &ElfImage,
    data: &[u8],
    roots: &[u64],
    decoded: &BTreeMap<u64, usize>,
) -> ExceptionCounts {
    let (lsda_roots, setjmp_roots) = resumable(image, data, roots, decoded);
    let resumable_functions = lsda_roots.union(&setjmp_roots).count() as u64;
    ExceptionCounts {
        fdes: image.fdes.len() as u64,
        lsdas: lsda_roots.len() as u64,
        setjmp_roots: setjmp_roots.len() as u64,
        resumable_functions,
    }
}

pub fn resumable(
    image: &ElfImage,
    data: &[u8],
    roots: &[u64],
    decoded: &BTreeMap<u64, usize>,
) -> (BTreeSet<u64>, BTreeSet<u64>) {
    let setjmp_targets: BTreeSet<u64> = image
        .dynamic
        .symbols
        .iter()
        .filter(|symbol| symbol.value != 0 && setjmp_name(&symbol.name))
        .map(|symbol| symbol.value)
        .collect();
    let mut setjmp_roots = BTreeSet::new();
    for address in decoded.keys() {
        let Some(code) = address::executable_bytes(image, data, *address) else {
            continue;
        };
        let instruction = Decoder::with_ip(64, code, *address, DecoderOptions::NONE).decode();
        if instruction.flow_control() == FlowControl::Call
            && setjmp_targets.contains(&instruction.near_branch_target())
            && let Some(owner) = roots
                .iter()
                .copied()
                .take_while(|root| root <= address)
                .last()
        {
            setjmp_roots.insert(owner);
        }
    }
    let lsda_roots: BTreeSet<u64> = image
        .fdes
        .iter()
        .filter(|fde| fde.lsda.is_some())
        .map(|fde| fde.start)
        .collect();
    (lsda_roots, setjmp_roots)
}

fn setjmp_name(name: &str) -> bool {
    let name = name.split(['#', '@']).next().unwrap_or(name);
    matches!(name, "setjmp" | "_setjmp" | "sigsetjmp" | "__sigsetjmp")
}
