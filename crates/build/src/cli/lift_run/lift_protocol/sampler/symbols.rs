//! Host address to lifted function: `lift-image.exe`'s own COFF symbol table. The image is linked
//! at a fixed base (`toolchain::IMAGE_FLAGS`) and llvm-mingw's linker keeps the table, so every
//! lifted function is there as `f_<guest address>` with its address, and the image needs no map
//! file and no new link (its hash stays the same). An address maps to the last function that
//! starts at or below it, inside a code section.

use crate::constants::sample as words;

/// Where the symbol table is, and the image's code sections, from the PE headers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub base: u64,
    /// Start and end (host addresses) of each code section, and its 1-based section number.
    pub code: Vec<(u64, u64, u16)>,
    /// Section number to its host address, for every section.
    pub sections: Vec<u64>,
    pub table_at: u64,
    pub symbols: u32,
}

/// Where a host address is.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Place {
    /// In the lifted function for this guest address.
    Lifted(u64),
    /// In another function of the image (the runner's), by its index in the table.
    Image(usize),
    /// Outside the image's code: a system library.
    Outside,
}

pub(crate) struct Symbols {
    starts: Vec<u64>,
    names: Vec<String>,
    code: Vec<(u64, u64)>,
}

fn field<const N: usize>(bytes: &[u8], at: usize, what: &str) -> Result<[u8; N], String> {
    bytes
        .get(at..at + N)
        .and_then(|slice| slice.try_into().ok())
        .ok_or_else(|| format!("lift-image.exe: {what} at {at:#x} is past the end"))
}

fn u16_at(bytes: &[u8], at: usize, what: &str) -> Result<u16, String> {
    field(bytes, at, what).map(u16::from_le_bytes)
}

fn u32_at(bytes: &[u8], at: usize, what: &str) -> Result<u32, String> {
    field(bytes, at, what).map(u32::from_le_bytes)
}

/// Reads the PE headers at the start of the image (`headers`, its first bytes).
pub(crate) fn layout(headers: &[u8]) -> Result<Layout, String> {
    let pe = u32_at(headers, words::PE_OFFSET_AT, "e_lfanew")? as usize;
    if &field::<4>(headers, pe, "PE signature")? != words::PE_SIGNATURE {
        return Err(format!("lift-image.exe: no PE signature at {pe:#x}"));
    }
    let coff = pe + 4;
    let sections = u16_at(headers, coff + 2, "NumberOfSections")? as usize;
    let table_at = u64::from(u32_at(headers, coff + 8, "PointerToSymbolTable")?);
    let symbols = u32_at(headers, coff + 12, "NumberOfSymbols")?;
    let optional_bytes = u16_at(headers, coff + 16, "SizeOfOptionalHeader")? as usize;
    let optional = coff + words::COFF_HEADER_BYTES;
    if u16_at(headers, optional, "optional header magic")? != words::PE32_PLUS_MAGIC {
        return Err(format!(
            "lift-image.exe: optional header at {optional:#x} is not PE32+"
        ));
    }
    let base = u64::from_le_bytes(field(
        headers,
        optional + words::IMAGE_BASE_AT,
        "ImageBase",
    )?);
    if table_at == 0 || symbols == 0 {
        return Err("lift-image.exe: PointerToSymbolTable is 0: the image has no symbols".into());
    }
    let mut layout = Layout {
        base,
        code: Vec::new(),
        sections: Vec::with_capacity(sections),
        table_at,
        symbols,
    };
    for index in 0..sections {
        let at = optional + optional_bytes + index * words::SECTION_BYTES;
        let size = u64::from(u32_at(headers, at + 8, "section VirtualSize")?);
        let start = base + u64::from(u32_at(headers, at + 12, "section VirtualAddress")?);
        let flags = u32_at(headers, at + 36, "section Characteristics")?;
        layout.sections.push(start);
        if flags & words::SECTION_CODE != 0 {
            layout.code.push((start, start + size, index as u16 + 1));
        }
    }
    Ok(layout)
}

/// One symbol record's name: inline, or in the string table that follows the records.
fn name(record: &[u8], strings: &[u8]) -> Option<String> {
    let bytes = if record[..4] == [0; 4] {
        let offset = u32::from_le_bytes(record[4..8].try_into().ok()?) as usize;
        let rest = strings.get(offset..)?;
        &rest[..rest.iter().position(|&byte| byte == 0)?]
    } else {
        let end = record[..8].iter().position(|&byte| byte == 0).unwrap_or(8);
        &record[..end]
    };
    Some(String::from_utf8_lossy(bytes).into_owned())
}

impl Symbols {
    /// The functions in `table`: the image's bytes from `layout.table_at` to its end.
    pub(crate) fn read(layout: &Layout, table: &[u8]) -> Result<Self, String> {
        let records = layout.symbols as usize * words::SYMBOL_BYTES;
        let strings = table.get(records..).ok_or_else(|| {
            format!(
                "lift-image.exe: {} symbols run past the file's end",
                layout.symbols
            )
        })?;
        let mut functions = Vec::new();
        let mut index = 0;
        while index < layout.symbols as usize {
            let record = &table[index * words::SYMBOL_BYTES..(index + 1) * words::SYMBOL_BYTES];
            let section = i16::from_le_bytes([record[12], record[13]]);
            let class = record[16];
            index += 1 + record[17] as usize;
            let keep = matches!(class, words::CLASS_EXTERNAL | words::CLASS_STATIC)
                && section > 0
                && layout.code.iter().any(|code| code.2 == section as u16);
            let Some(name) = keep.then(|| name(record, strings)).flatten() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let value = u64::from(u32::from_le_bytes(
                record[8..12].try_into().unwrap_or([0; 4]),
            ));
            let start = layout.sections[section as usize - 1] + value;
            functions.push((start, name));
        }
        let code = layout
            .code
            .iter()
            .map(|&(start, end, _)| (start, end))
            .collect();
        Ok(Self::new(functions, code))
    }

    /// From functions and code ranges (host addresses). At one address an `f_` name wins.
    pub(crate) fn new(mut functions: Vec<(u64, String)>, code: Vec<(u64, u64)>) -> Self {
        let lifted = |name: &str| !name.starts_with(words::LIFTED_PREFIX);
        functions.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| lifted(&a.1).cmp(&lifted(&b.1))));
        functions.dedup_by_key(|function| function.0);
        let (starts, names) = functions.into_iter().unzip();
        Self {
            starts,
            names,
            code,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.starts.len()
    }

    pub(crate) fn name(&self, index: usize) -> &str {
        self.names.get(index).map_or("?", String::as_str)
    }

    pub(crate) fn place(&self, rip: u64) -> Place {
        if !self
            .code
            .iter()
            .any(|&(start, end)| (start..end).contains(&rip))
        {
            return Place::Outside;
        }
        let Some(index) = self
            .starts
            .partition_point(|&start| start <= rip)
            .checked_sub(1)
        else {
            return Place::Outside;
        };
        let name = &self.names[index];
        match name.strip_prefix(words::LIFTED_PREFIX) {
            Some(hex) => u64::from_str_radix(hex, 16).map_or(Place::Image(index), Place::Lifted),
            None => Place::Image(index),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/sampler_symbols.rs"]
mod tests;
