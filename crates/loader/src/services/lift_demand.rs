use std::collections::BTreeSet;

use crate::analysis::{bounds, cfg};
use crate::formats::address;
use crate::model::{ElfImage, Error, LiftFunction, LiftInstruction};

pub fn discover(
    image: &ElfImage,
    data: &[u8],
    initial: impl IntoIterator<Item = u64>,
    strong: &BTreeSet<u64>,
) -> Result<Vec<LiftFunction>, Error> {
    let mut pending: BTreeSet<u64> = initial
        .into_iter()
        .filter(|root| !strong.contains(root))
        .collect();
    let mut seen = strong.clone();
    let mut functions = Vec::new();
    while let Some(root) = pending.pop_first() {
        if !seen.insert(root) {
            continue;
        }
        let analysis = cfg::analyze_function(image, data, root)?;
        let end = bounds::demand_end(image, root, strong);
        let instructions = instructions(image, data, root, end, &analysis.code_extents)?;
        if instructions.is_empty() {
            continue;
        }
        functions.push(LiftFunction {
            start: root,
            end: instructions.last().map_or(root, |instruction| {
                instruction.address + instruction.bytes.len() as u64
            }),
            resumable: false,
            instructions,
        });
        pending.extend(
            analysis
                .functions
                .into_iter()
                .filter(|target| !seen.contains(target)),
        );
    }
    Ok(functions)
}

fn instructions(
    image: &ElfImage,
    data: &[u8],
    root: u64,
    end: u64,
    decoded: &std::collections::BTreeMap<u64, usize>,
) -> Result<Vec<LiftInstruction>, Error> {
    decoded
        .iter()
        .filter(|(address, _)| root <= **address && **address < end)
        .map(|(&address, &size)| {
            let bytes = address::virtual_bytes(image, data, address, size as u64, "demand root")?;
            Ok(LiftInstruction {
                address,
                bytes: bytes.to_vec(),
            })
        })
        .collect()
}
