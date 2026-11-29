//! LSDA action chains and reverse-growing type tables.

use std::collections::{BTreeMap, BTreeSet};

use crate::constants::{DW_EH_PE_INDIRECT, MAX_LSDA_ACTIONS};
use crate::formats::{address, dwarf};
use crate::model::{Action, ElfImage, Error};

type PendingSite = (u64, u64, Option<u64>, u64);

pub fn actions(
    reader: &dwarf::Reader<'_>,
    base: usize,
    limit: usize,
    sites: &[PendingSite],
) -> Result<(Vec<Action>, BTreeMap<usize, usize>), Error> {
    let mut records = BTreeMap::<usize, (i64, Option<usize>)>::new();
    for action in sites
        .iter()
        .map(|site| site.3)
        .filter(|action| *action != 0)
    {
        let start = base
            .checked_add(action as usize - 1)
            .ok_or_else(|| reader.error("LSDA action offset", "offset overflow"))?;
        read_chain(reader, base, limit, start, &mut records)?;
    }
    let indices: BTreeMap<usize, usize> = records
        .keys()
        .enumerate()
        .map(|(index, at)| (*at, index))
        .collect();
    let actions = records
        .iter()
        .map(|(_, (filter, next))| Action {
            filter: *filter,
            next: next.map(|at| indices[&at]),
        })
        .collect();
    Ok((actions, indices))
}

fn read_chain(
    reader: &dwarf::Reader<'_>,
    base: usize,
    limit: usize,
    start: usize,
    records: &mut BTreeMap<usize, (i64, Option<usize>)>,
) -> Result<(), Error> {
    let mut current = Some(start);
    let mut chain = BTreeSet::new();
    while let Some(at) = current {
        if at < base || at >= limit {
            return Err(reader.error("LSDA action chain", "offset leaves action table"));
        }
        if !chain.insert(at) {
            return Err(reader.error("LSDA action chain", "cycle detected"));
        }
        if records.len() >= MAX_LSDA_ACTIONS {
            return Err(reader.error("LSDA action table", "action limit exceeded"));
        }
        if let Some(record) = records.get(&at) {
            current = record.1;
            continue;
        }
        let mut item = dwarf::Reader::new(
            reader.file,
            &reader.data[at..limit],
            reader.base + at as u64,
        );
        let filter = item.sleb("LSDA action filter")?;
        let next_field = at
            .checked_add(item.cursor)
            .ok_or_else(|| item.error("LSDA action next", "offset overflow"))?;
        let displacement = item.sleb("LSDA action next")?;
        let next = if displacement == 0 {
            None
        } else {
            Some(
                add_signed(next_field, displacement)
                    .ok_or_else(|| item.error("LSDA action next", "offset overflow"))?,
            )
        };
        records.insert(at, (filter, next));
        current = next;
    }
    Ok(())
}

pub fn types(
    image: &ElfImage,
    bytes: &[u8],
    reader: &dwarf::Reader<'_>,
    encoding: u8,
    base: Option<u64>,
    count: usize,
) -> Result<Vec<u64>, Error> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let size = match encoding & 0x0f {
        0x02 | 0x0a => 2,
        0x03 | 0x0b => 4,
        0x00 | 0x04 | 0x0c => 8,
        form => {
            return Err(reader.error(
                "LSDA type encoding",
                format!("unsupported reverse format 0x{form:x}"),
            ));
        }
    };
    let base =
        base.ok_or_else(|| reader.error("LSDA type table", "positive filter without type table"))?;
    let mut types = Vec::with_capacity(count);
    for index in 1..=count {
        let at = base
            .checked_sub((index * size) as u64)
            .ok_or_else(|| reader.error("LSDA type table", "entry underflow"))?;
        let raw = address::virtual_bytes(image, bytes, at, size as u64, "LSDA type entry")?;
        let mut item = dwarf::Reader::new(reader.file, raw, at);
        let value = item.encoded(encoding & !DW_EH_PE_INDIRECT, base, "LSDA type entry")?;
        types.push(dwarf::resolve_indirect(
            image,
            bytes,
            encoding,
            value,
            "LSDA type entry",
        )?);
    }
    Ok(types)
}

fn add_signed(value: usize, displacement: i64) -> Option<usize> {
    if displacement >= 0 {
        value.checked_add(displacement as usize)
    } else {
        value.checked_sub(displacement.unsigned_abs() as usize)
    }
}
