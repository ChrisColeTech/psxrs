//! A module's exported functions, read from its file: a sample outside the image is named by
//! the export at or below it (`ntdll.dll!NtWaitForSingleObject`), so a wait, a yield and an
//! exception's dispatch are told apart. A function that isn't exported takes the name of the
//! export before it, which the report shows as `+offset`. Forwarded exports are skipped.

/// The fields of a PE file this reads (PE32+ only).
const PE_OFFSET_AT: usize = 0x3c;
const PE32_PLUS: u16 = 0x20b;
const EXPORT_DIRECTORY_IN_OPTIONAL: usize = 112;
const SECTION_BYTES: usize = 40;

/// Exported functions by their offset in the loaded module (RVA), sorted.
#[derive(Default)]
pub(crate) struct Exports(Vec<(u32, String)>);

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl Exports {
    /// The exports of the PE file `bytes`; none when it has no export table or can't be read.
    pub(crate) fn read(bytes: &[u8]) -> Self {
        Self(read_table(bytes).unwrap_or_default())
    }

    /// The export at or below `rva`, and how far past it `rva` is.
    pub(crate) fn at(&self, rva: u32) -> Option<(usize, u32)> {
        let index = self
            .0
            .partition_point(|&(start, _)| start <= rva)
            .checked_sub(1)?;
        Some((index, rva - self.0[index].0))
    }

    /// Exports at these offsets, for tests.
    #[cfg(test)]
    pub(crate) fn of(mut list: Vec<(u32, String)>) -> Self {
        list.sort_unstable();
        Self(list)
    }

    pub(crate) fn name(&self, index: usize) -> &str {
        self.0.get(index).map_or("?", |it| it.1.as_str())
    }
}

fn read_table(bytes: &[u8]) -> Option<Vec<(u32, String)>> {
    let pe = u32_at(bytes, PE_OFFSET_AT)? as usize;
    (bytes.get(pe..pe + 4)? == b"PE\0\0").then_some(())?;
    let coff = pe + 4;
    let sections = usize::from(u16_at(bytes, coff + 2)?);
    let optional = coff + 20;
    let optional_bytes = usize::from(u16_at(bytes, coff + 16)?);
    (u16_at(bytes, optional)? == PE32_PLUS).then_some(())?;
    let directory = u32_at(bytes, optional + EXPORT_DIRECTORY_IN_OPTIONAL)?;
    let directory_bytes = u32_at(bytes, optional + EXPORT_DIRECTORY_IN_OPTIONAL + 4)?;
    let table = optional + optional_bytes;
    let file_at = |rva: u32| {
        (0..sections).find_map(|index| {
            let at = table + index * SECTION_BYTES;
            let (size, start) = (u32_at(bytes, at + 8)?, u32_at(bytes, at + 12)?);
            let (raw, raw_at) = (u32_at(bytes, at + 16)?, u32_at(bytes, at + 20)?);
            let inside = rva >= start && rva - start < size.max(raw);
            inside.then(|| (rva - start + raw_at) as usize)
        })
    };
    let export = file_at(directory)?;
    let names = u32_at(bytes, export + 24)? as usize;
    let (functions, name_list) = (u32_at(bytes, export + 28)?, u32_at(bytes, export + 32)?);
    let ordinals = file_at(u32_at(bytes, export + 36)?)?;
    let (functions, name_list) = (file_at(functions)?, file_at(name_list)?);
    let forwarded = |rva: u32| rva >= directory && rva - directory < directory_bytes;
    let mut found = Vec::with_capacity(names);
    for index in 0..names {
        let name_at = file_at(u32_at(bytes, name_list + index * 4)?)?;
        let end = bytes.get(name_at..)?.iter().position(|byte| *byte == 0)?;
        let name = String::from_utf8_lossy(&bytes[name_at..name_at + end]).into_owned();
        let ordinal = usize::from(u16_at(bytes, ordinals + index * 2)?);
        let rva = u32_at(bytes, functions + ordinal * 4)?;
        if !forwarded(rva) {
            found.push((rva, name));
        }
    }
    found.sort_unstable();
    Some(found)
}

#[cfg(test)]
#[path = "../../tests/sampler_exports.rs"]
mod tests;
